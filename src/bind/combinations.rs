//! Materialize only complete rows of a bounded product of independent
//! spelling choices. Each axis is computed once. The last varies fastest,
//! preserving the order of the former prefix expansion.
pub(crate) fn combinations<T>(choices: &[Vec<T>], limit: usize, mut emit: impl FnMut(&[&T])) {
    if limit == 0 || choices.iter().any(Vec::is_empty) {
        return;
    }
    let mut indices = vec![0; choices.len()];
    let mut row: Vec<_> = choices.iter().map(|axis| &axis[0]).collect();
    for _ in 0..limit {
        emit(&row);
        let mut k = choices.len();
        loop {
            if k == 0 {
                return;
            }
            k -= 1;
            indices[k] += 1;
            if let Some(next) = choices[k].get(indices[k]) {
                row[k] = next;
                break;
            }
            indices[k] = 0;
            row[k] = &choices[k][0];
        }
    }
}
