//! Stable bounded storage. Admission is explicit; exhausted pools never grow.
#[derive(Debug)]
pub struct Pool<T, const N: usize> {
    items: Vec<T>,
}
impl<T, const N: usize> Default for Pool<T, N> {
    fn default() -> Self {
        Self {
            items: Vec::with_capacity(N),
        }
    }
}
impl<T, const N: usize> Pool<T, N> {
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn admit(&mut self, value: T) -> bool {
        if self.items.len() >= N {
            return false;
        }
        self.items.push(value);
        true
    }
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        self.items.retain(keep)
    }
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.items.iter_mut()
    }
}
#[cfg(test)]
#[test]
fn capacity_and_reuse() {
    let mut p = Pool::<u32, 2>::default();
    assert!(p.admit(7) && p.admit(8) && !p.admit(9));
    p.retain(|x| *x == 8);
    assert!(p.admit(10));
    assert_eq!(p.iter().copied().collect::<Vec<_>>(), vec![8, 10]);
}
