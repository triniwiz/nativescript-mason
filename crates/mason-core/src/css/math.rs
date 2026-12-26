//! Math expressions a style slot can't hold: `min()`, `max()` and `clamp()` that mix a
//! percentage with a length. Each distinct one is kept once, and the slot stores its number.

use parking_lot::RwLock;
use smallvec::SmallVec;
use std::collections::HashMap;

/// One step of an expression in postfix order; lengths are platform pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// `percent * basis + length`
    Linear(f32, f32),
    Min(u32),
    Max(u32),
    Add,
    Scale(f32),
}

impl Op {
    fn key(self) -> (u8, u32, u32) {
        match self {
            Op::Linear(p, l) => (0, p.to_bits(), l.to_bits()),
            Op::Min(n) => (1, n, 0),
            Op::Max(n) => (2, n, 0),
            Op::Add => (3, 0, 0),
            Op::Scale(k) => (4, k.to_bits(), 0),
        }
    }
}

/// Ids stay exact in a calc handle, which keeps 20 bits of the number they are stored as.
const LIMIT: usize = 1 << 20;

#[derive(Default)]
struct Table {
    ids: HashMap<Box<[(u8, u32, u32)]>, u32>,
    expressions: Vec<Box<[Op]>>,
}

static TABLE: RwLock<Option<Table>> = RwLock::new(None);

/// The number of an expression, from 1; `None` when the table is full.
pub fn intern(ops: &[Op]) -> Option<u32> {
    let key: Box<[_]> = ops.iter().map(|op| op.key()).collect();
    let mut table = TABLE.write();
    let table = table.get_or_insert_with(Table::default);
    if let Some(id) = table.ids.get(&key) {
        return Some(*id);
    }
    if table.expressions.len() + 1 >= LIMIT {
        return None;
    }
    table.expressions.push(ops.into());
    let id = table.expressions.len() as u32;
    table.ids.insert(key, id);
    Some(id)
}

/// The value of expression `id` against `basis`, 0 for an unknown one.
pub fn resolve(id: u32, basis: f32) -> f32 {
    let table = TABLE.read();
    table
        .as_ref()
        .and_then(|t| t.expressions.get((id as usize).wrapping_sub(1)))
        .map_or(0.0, |ops| evaluate(ops, basis))
}

pub fn evaluate(ops: &[Op], basis: f32) -> f32 {
    let mut stack: SmallVec<[f32; 8]> = SmallVec::new();
    for op in ops {
        match *op {
            Op::Linear(p, l) => stack.push(p * basis + l),
            Op::Min(n) | Op::Max(n) => {
                let from = stack.len().saturating_sub(n as usize);
                let pick = if matches!(op, Op::Min(_)) { f32::min } else { f32::max };
                let v = stack.drain(from..).reduce(pick).unwrap_or(0.0);
                stack.push(v);
            }
            Op::Add => {
                let v = stack.pop().unwrap_or(0.0);
                *stack.last_mut().unwrap_or(&mut 0.0) += v;
            }
            Op::Scale(k) => *stack.last_mut().unwrap_or(&mut 0.0) *= k,
        }
    }
    stack.pop().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_are_shared_and_resolved() {
        let clamp = [Op::Linear(0.0, 100.0), Op::Linear(0.5, 0.0), Op::Linear(0.0, 300.0), Op::Min(2), Op::Max(2)];
        let id = intern(&clamp).unwrap();
        assert_eq!(intern(&clamp), Some(id));
        assert_eq!([100.0, 400.0, 1000.0].map(|b| resolve(id, b)), [100.0, 200.0, 300.0]);
        assert_ne!(intern(&[Op::Linear(1.0, -20.0), Op::Linear(0.0, 600.0), Op::Min(2)]), Some(id));
        assert_eq!(evaluate(&[Op::Linear(1.0, 0.0), Op::Linear(0.0, 5.0), Op::Max(2), Op::Scale(-2.0), Op::Linear(0.0, 1.0), Op::Add], 10.0), -19.0);
        assert_eq!(resolve(u32::MAX, 5.0), 0.0);
    }
}
