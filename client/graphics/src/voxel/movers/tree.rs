//! 包围盒树：按最长的方向对半分到每片叶子几个面，再按先序排成一列。
//! 每个节点记着“没碰到时跳到哪个节点”，着色器不用栈，一个循环走完。
use super::quad::Quad;
use super::MOST;
use glam::Vec3;

/// 一片叶子最多几个面。
const LEAF: usize = 4;
/// 对半分时每半至少两个面，所以叶子不会多于面数的一半，节点总数不会多于面数。
const MOST_NODES: usize = MOST;
const _: () = assert!(MOST <= 1 << 12);

pub(super) type Word = [u32; 4];
/// 缓冲要放得下多少项：一项表头，每个节点两项，每个面三项。
pub(super) const MOST_WORDS: usize = 1 + 2 * MOST_NODES + 3 * MOST;

struct Node {
    bounds: [Vec3; 2],
    /// 碰不到这个盒子时接着看哪个节点；等于节点总数时走完了。
    skip: u32,
    /// 叶子的第一个面和面数，不是叶子时面数为 0。
    first: u32,
    count: u32,
    /// 每个射线方向象限占四位。叶子每位对应一个背面，内节点只记整棵子树是否背面。
    back: u32,
}

/// 排树时只搬这几项，不搬整个面。
#[derive(Clone, Copy)]
struct Boxed {
    bounds: [Vec3; 2],
    /// 原来是第几个面。
    quad: u32,
    back_octants: u8,
}

impl Boxed {
    /// 中心坐标的两倍，只用来比先后。
    fn middle(&self, axis: usize) -> f32 {
        self.bounds[0][axis] + self.bounds[1][axis]
    }
}

fn around(boxes: &[Boxed]) -> [Vec3; 2] {
    boxes
        .iter()
        .fold([Vec3::MAX, Vec3::MIN], |[a, b], Boxed { bounds, .. }| {
            [a.min(bounds[0]), b.max(bounds[1])]
        })
}

/// 把八个方向位分别放到八个四位组的最低位。
fn spread_octants(octants: u8) -> u32 {
    let bits = u32::from(octants);
    let bits = (bits | bits << 12) & 0x000f_000f;
    let bits = (bits | bits << 6) & 0x0303_0303;
    (bits | bits << 3) & 0x1111_1111
}

fn grow(nodes: &mut Vec<Node>, boxes: &mut [Boxed], first: usize) -> u8 {
    let me = nodes.len();
    let bounds = around(boxes);
    let leaf = boxes.len() <= LEAF;
    nodes.push(Node {
        bounds,
        skip: 0,
        first: first as u32,
        count: if leaf { boxes.len() as u32 } else { 0 },
        back: 0,
    });
    let all_back = if leaf {
        let mut all_back = 0xff;
        let mut back = 0xffff_ffff;
        for (q, b) in boxes.iter().enumerate() {
            let front = spread_octants(!b.back_octants);
            back &= !(front << q);
            all_back &= b.back_octants;
        }
        nodes[me].back = back;
        all_back
    } else {
        let size = bounds[1] - bounds[0];
        let axis = (0..3).fold(0, |a, b| if size[b] > size[a] { b } else { a });
        let half = boxes.len() / 2;
        boxes.select_nth_unstable_by(half, |a, b| a.middle(axis).total_cmp(&b.middle(axis)));
        let (left, right) = boxes.split_at_mut(half);
        let all_back = grow(nodes, left, first) & grow(nodes, right, first + half);
        nodes[me].back = spread_octants(all_back) * 0xf;
        all_back
    };
    nodes[me].skip = nodes.len() as u32;
    all_back
}

/// 排好树，返回整份缓冲的内容。`quads` 不能为空。
pub(super) fn pack(quads: &[Quad]) -> Vec<Word> {
    let boxed = |(i, q): (usize, &Quad)| Boxed {
        bounds: q.bounds(),
        quad: i as u32,
        back_octants: q.back_octants(),
    };
    let mut boxes: Vec<_> = quads.iter().enumerate().map(boxed).collect();
    let mut nodes = Vec::with_capacity(quads.len());
    grow(&mut nodes, &mut boxes, 0);
    let start = 1 + 2 * nodes.len();
    let mut words = Vec::with_capacity(start + 3 * quads.len());
    words.push([nodes.len() as u32, start as u32, 0, 0]);
    for n in &nodes {
        let [lo, hi] = n.bounds.map(|v| v.to_array().map(f32::to_bits));
        // 节点跳转占 16 位。面起点占 12 位，后接 4 位面数。
        words.push([lo[0], lo[1], lo[2], n.skip | ((n.back & 0xffff) << 16)]);
        words.push([
            hi[0],
            hi[1],
            hi[2],
            n.first | (n.count << 12) | (n.back & 0xffff_0000),
        ]);
    }
    words.extend(boxes.iter().flat_map(|b| quads[b.quad as usize].packed()));
    words
}
