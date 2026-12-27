//! 逐格追光。

use super::*;

#[derive(Clone)]
struct Ray {
    at: Cell,
    heading: Heading,
    band: Band,
    strength: u32,
    travelled: u32,
    /// 经过的光学件，含激光器。
    via: Vec<Cell>,
}

impl Layout {
    /// `at` 这件是否受振：附近有振源而且脚下没垫地基。
    pub fn shaken(&self, at: Cell) -> bool {
        let [x, y, z] = at;
        if self.pads.contains(&[x, y.wrapping_sub(1), z]) {
            return false;
        }
        self.shakers.iter().any(|&[sx, sy, sz]| {
            x.abs_diff(sx) <= SHAKE_REACH && z.abs_diff(sz) <= SHAKE_REACH && y.abs_diff(sy) <= 1
        })
    }

    /// 追全部激光器的光。`solid` 回答某格是否挡光（光学件自己的格子不会问）。
    pub fn solve(&self, solid: &dyn Fn(Cell) -> bool) -> Solution {
        let mut out = Solution::default();
        let mut rays = Vec::new();
        for (&at, &element) in &self.elements {
            match element {
                Element::Station(_) => {
                    out.stations.insert(at, Verdict::Dark);
                }
                Element::Laser(band, heading) => rays.push(Ray {
                    at,
                    heading,
                    band,
                    strength: band.strength(),
                    travelled: 0,
                    via: vec![at],
                }),
                _ => {}
            }
        }
        while let Some(ray) = rays.pop() {
            self.follow(ray, solid, &mut rays, &mut out);
        }
        out
    }

    fn follow(
        &self,
        mut ray: Ray,
        solid: &dyn Fn(Cell) -> bool,
        rays: &mut Vec<Ray>,
        out: &mut Solution,
    ) {
        while ray.travelled < RANGE {
            ray.at = ray.heading.step(ray.at);
            ray.travelled += 1;
            out.path.insert(ray.at);
            match self.elements.get(&ray.at) {
                None if solid(ray.at) => return,
                None => {}
                Some(&Element::Mirror(band, to)) | Some(&Element::Splitter(band, to)) => {
                    // 同一面镜子不过两次，绕圈到此为止。
                    if band != ray.band || ray.via.contains(&ray.at) || ray.via.len() > MAX_OPTICS {
                        return;
                    }
                    ray.via.push(ray.at);
                    if matches!(self.elements[&ray.at], Element::Mirror(..)) {
                        ray.strength = ray.strength * 9 / 10;
                        ray.heading = to;
                    } else {
                        ray.strength = ray.strength * 9 / 20;
                        rays.push(Ray {
                            heading: to,
                            ..ray.clone()
                        });
                    }
                }
                Some(&Element::Station(job)) => {
                    let verdict = self.judge(job, &ray);
                    let slot = out.stations.entry(ray.at).or_insert(Verdict::Dark);
                    if verdict.rank() > slot.rank() {
                        *slot = verdict;
                    }
                    return;
                }
                Some(Element::Laser(..)) => return,
            }
        }
    }

    fn judge(&self, job: Job, ray: &Ray) -> Verdict {
        if ray.strength < job.needs() {
            return Verdict::Weak;
        }
        let parts = ray.via.iter().chain([&ray.at]);
        let shaken = parts.filter(|&&p| self.shaken(p)).count() as u32;
        let spot = if job.suits(ray.band) { 0 } else { MISMATCH };
        let quality = 100u32.saturating_sub(spot + SHAKE * shaken);
        if quality < MIN_QUALITY {
            return Verdict::Scattered;
        }
        Verdict::Lit(Reading {
            band: ray.band,
            strength: ray.strength,
            quality,
        })
    }
}
