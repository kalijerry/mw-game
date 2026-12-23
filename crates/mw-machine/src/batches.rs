//! Private storage for one certified solid batch. Its recipe is fixed even
//! when the player changes orders. Save records still use the general Batch.
mod solid;
use crate::machine::{Batch, Order};
use crate::{FluidId, ItemId, Mode};

#[derive(Clone, Debug)]
pub(crate) struct Single {
    seq: u64,
    recipe_id: u32,
    min_tier: u8,
    in_len: u8,
    out_len: u8,
    mode: Mode,
    progress_ms: u64,
    inputs: [(ItemId, u32); 2],
    outputs: [(ItemId, u32); 2],
}

#[derive(Clone, Debug)]
pub(crate) enum Batches {
    Simple(Single),
    General(Vec<Batch>),
}

// Borrow the same information regardless of representation. Even queries
// after a cancellation must see the original materials and speed.
#[derive(PartialEq, Eq)]
pub(crate) struct Running<'a> {
    pub seq: u64,
    pub recipe_id: u32,
    pub min_tier: u8,
    pub mode: Mode,
    pub progress_ms: u64,
    pub inputs: &'a [(ItemId, u32)],
    pub outputs: &'a [(ItemId, u32)],
    pub fluid_in: &'a [(FluidId, u32)],
    pub fluid_out: &'a [(FluidId, u32)],
}

impl Single {
    fn into_batch(self) -> Batch {
        Batch {
            seq: self.seq,
            recipe_id: self.recipe_id,
            min_tier: self.min_tier,
            mode: self.mode,
            progress_ms: self.progress_ms,
            inputs: self.inputs[..usize::from(self.in_len)].to_vec(),
            outputs: self.outputs[..usize::from(self.out_len)].to_vec(),
            fluid_in: vec![],
            fluid_out: vec![],
        }
    }

    pub(crate) fn is_done(&self) -> bool {
        self.progress_ms >= self.mode.duration_ms
    }

    pub(crate) fn outputs_copy(&self) -> ([(ItemId, u32); 2], usize) {
        (self.outputs, usize::from(self.out_len))
    }
}

impl Default for Batches {
    fn default() -> Self {
        Self::General(Vec::new())
    }
}

impl PartialEq for Batches {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Batches {
    // Only after request_window proved this one-slot recipe and its order.
    pub(crate) fn single(
        order: &Order,
        seq: u64,
        progress_ms: u64,
        mode: Mode,
        input: (ItemId, u32),
        output: (ItemId, u32),
    ) -> Self {
        let r = &order.recipe;
        debug_assert_eq!(r.inputs, [input]);
        debug_assert_eq!(r.outputs, [output]);
        debug_assert_eq!(mode, r.modes[order.mode]);
        debug_assert_eq!(r.fluids, Default::default());
        Self::solid(order, seq, progress_ms, mode, &[input], &[output])
    }

    /// 无流体且输入、输出各不超过两项的单槽批次，免堆分配。
    #[inline]
    pub(crate) fn solid(
        order: &Order,
        seq: u64,
        progress_ms: u64,
        mode: Mode,
        raw_in: &[(ItemId, u32)],
        raw_out: &[(ItemId, u32)],
    ) -> Self {
        debug_assert!(raw_in.len() <= 2 && raw_out.len() <= 2);
        let mut inputs = [(0, 0); 2];
        inputs[..raw_in.len()].copy_from_slice(raw_in);
        let mut outputs = [(0, 0); 2];
        outputs[..raw_out.len()].copy_from_slice(raw_out);
        Self::Simple(Single {
            seq,
            recipe_id: order.recipe.id,
            min_tier: order.recipe.min_tier,
            in_len: raw_in.len() as u8,
            out_len: raw_out.len() as u8,
            mode,
            progress_ms,
            inputs,
            outputs,
        })
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Simple(_) => 1,
            Self::General(v) => v.len(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Running<'_>> {
        let (one, rest): (_, &[Batch]) = match self {
            Self::Simple(b) => (
                Some(Running {
                    seq: b.seq,
                    recipe_id: b.recipe_id,
                    min_tier: b.min_tier,
                    mode: b.mode,
                    progress_ms: b.progress_ms,
                    inputs: &b.inputs[..usize::from(b.in_len)],
                    outputs: &b.outputs[..usize::from(b.out_len)],
                    fluid_in: &[],
                    fluid_out: &[],
                }),
                &[],
            ),
            Self::General(v) => (None, v),
        };
        one.into_iter().chain(rest.iter().map(|b| Running {
            seq: b.seq,
            recipe_id: b.recipe_id,
            min_tier: b.min_tier,
            mode: b.mode,
            progress_ms: b.progress_ms,
            inputs: &b.inputs,
            outputs: &b.outputs,
            fluid_in: &b.fluid_in,
            fluid_out: &b.fluid_out,
        }))
    }

    pub(crate) fn progress_mut(&mut self, powered: &[bool], mut f: impl FnMut(&mut u64, Mode)) {
        match self {
            Self::Simple(b) => {
                if powered.first().copied().unwrap_or(false) {
                    f(&mut b.progress_ms, b.mode);
                }
            }
            Self::General(v) => {
                for (batch, &on) in v.iter_mut().zip(powered) {
                    if on {
                        f(&mut batch.progress_ms, batch.mode);
                    }
                }
            }
        }
    }

    pub(crate) fn clock(&mut self) -> (&mut u64, &mut u64) {
        match self {
            Self::Simple(b) => (&mut b.seq, &mut b.progress_ms),
            Self::General(v) => {
                let b = &mut v[0];
                (&mut b.seq, &mut b.progress_ms)
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        match self {
            Self::Simple(_) => *self = Self::default(),
            Self::General(v) => v.clear(),
        }
    }

    pub(crate) fn into_vec(self) -> Vec<Batch> {
        match self {
            Self::Simple(b) => vec![b.into_batch()],
            Self::General(v) => v,
        }
    }

    // Expand only when returning to the general event driver.
    pub(crate) fn general(&mut self) -> &mut Vec<Batch> {
        if let Self::General(v) = self {
            return v;
        }
        let v = std::mem::take(self).into_vec();
        *self = Self::General(v);
        let Self::General(v) = self else {
            unreachable!()
        };
        v
    }
}
