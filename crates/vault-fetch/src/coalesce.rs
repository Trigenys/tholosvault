//! Fusion de plages (TV-RD-010) : arbitrage entre le nombre de requêtes et les
//! octets lus en trop.
//!
//! Une lecture distante coûte un temps fixe par requête (aller-retour, en-têtes)
//! plus un temps par octet. Exprimé en octets, le coût fixe d'une requête vaut
//! `g = RTT × débit`. Fusionner deux plages séparées par un trou de `t` octets
//! supprime une requête et ajoute `t` octets transférés. La fusion est donc
//! rentable exactement quand `t < g`.
//!
//! Sans plafond de taille (`max_len = u64::MAX`), le coût total se décompose
//! trou par trou : chaque décision est indépendante des autres. Le seuil
//! `max_gap = g` donne alors le plan de coût minimal, ce que vérifie un test par
//! énumération exhaustive. Avec un plafond, le glouton reste valide mais n'est
//! plus garanti optimal.
//!
//! Antériorité : Apache Arrow (`ReadRangeCache`, `hole_size_limit` et
//! `range_size_limit`) applique la même règle aux lectures Parquet sur S3.

use std::ops::Range;

/// Paramètres de fusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalesceParams {
    /// Trou maximal (en octets) comblé pour fusionner deux plages.
    pub max_gap: u64,
    /// Taille maximale d'une plage fusionnée. Une plage d'entrée plus grande
    /// reste seule ; des plages qui se chevauchent sont toujours fusionnées
    /// (aucun octet n'est demandé deux fois).
    pub max_len: u64,
}

impl CoalesceParams {
    /// Fusion des seules plages contiguës ou chevauchantes.
    pub const EXACT: Self = Self {
        max_gap: 0,
        max_len: u64::MAX,
    };

    /// Seuil de coût minimal pour un coût de requête exprimé en octets
    /// (`RTT × débit`), sans plafond de taille.
    pub fn for_request_cost(request_cost_bytes: u64) -> Self {
        Self {
            max_gap: request_cost_bytes,
            max_len: u64::MAX,
        }
    }

    /// Vrai si `next`, qui commence à la fin de `last` ou après, doit rejoindre
    /// `last` dans la même requête : trou au plus `max_gap`, plage fusionnée au
    /// plus `max_len`.
    pub fn joins(&self, last: &Range<u64>, next: &Range<u64>) -> bool {
        next.start - last.end <= self.max_gap && next.end - last.start <= self.max_len
    }
}

/// Fusionne des plages d'octets en requêtes. L'entrée peut être dans le
/// désordre, contenir des plages vides (ignorées), adjacentes ou chevauchantes.
/// La sortie est triée, sans chevauchement, et couvre toute l'entrée.
pub fn coalesce(ranges: &[Range<u64>], p: CoalesceParams) -> Vec<Range<u64>> {
    let mut sorted: Vec<Range<u64>> = ranges.iter().filter(|r| !r.is_empty()).cloned().collect();
    sorted.sort_unstable_by_key(|r| (r.start, r.end));
    let mut out: Vec<Range<u64>> = Vec::with_capacity(sorted.len());
    for r in sorted {
        if let Some(last) = out.last_mut() {
            if r.start <= last.end {
                // Chevauchement ou inclusion : fusion obligatoire.
                last.end = last.end.max(r.end);
                continue;
            }
            if p.joins(last, &r) {
                last.end = r.end;
                continue;
            }
        }
        out.push(r);
    }
    out
}

/// Octets demandés par un plan de requêtes.
pub fn requested_bytes(requests: &[Range<u64>]) -> u64 {
    requests.iter().map(|r| r.end - r.start).sum()
}

/// Coût d'un plan en octets-équivalents : `requêtes × coût d'une requête +
/// octets demandés`.
pub fn request_cost(requests: &[Range<u64>], request_cost_bytes: u64) -> u128 {
    requests.len() as u128 * u128::from(request_cost_bytes) + u128::from(requested_bytes(requests))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct XorShift(u64);
    impl XorShift {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn union_len(ranges: &[Range<u64>]) -> u64 {
        requested_bytes(&coalesce(ranges, CoalesceParams::EXACT))
    }

    #[test]
    fn empty_and_empty_ranges() {
        assert!(coalesce(&[], CoalesceParams::EXACT).is_empty());
        assert!(coalesce(&[5..5, 9..9], CoalesceParams::EXACT).is_empty());
    }

    #[test]
    fn adjacent_merge_with_zero_gap() {
        let out = coalesce(&[10..20, 0..10, 20..25], CoalesceParams::EXACT);
        assert_eq!(out, vec![0..25]);
    }

    #[test]
    fn overlapping_and_nested_merge() {
        let out = coalesce(&[0..10, 5..15, 6..7, 30..40], CoalesceParams::EXACT);
        assert_eq!(out, vec![0..15, 30..40]);
    }

    #[test]
    fn gap_threshold_is_inclusive() {
        let p = CoalesceParams {
            max_gap: 5,
            max_len: u64::MAX,
        };
        assert_eq!(coalesce(&[0..10, 15..20], p), vec![0..20]);
        assert_eq!(coalesce(&[0..10, 16..20], p), vec![0..10, 16..20]);
    }

    #[test]
    fn max_len_caps_gap_merges_but_not_overlaps() {
        let p = CoalesceParams {
            max_gap: 100,
            max_len: 20,
        };
        assert_eq!(coalesce(&[0..10, 12..20, 25..30], p), vec![0..20, 25..30]);
        // Plage d'entrée plus grande que max_len : seule.
        assert_eq!(coalesce(&[0..50, 60..61], p), vec![0..50, 60..61]);
        // Chevauchement au-delà de max_len : fusionné quand même.
        assert_eq!(coalesce(&[0..15, 10..30], p), vec![0..30]);
    }

    #[test]
    fn output_is_sorted_disjoint_and_covers_input() {
        let mut rng = XorShift(0x7E57_0010);
        for _ in 0..500 {
            let n = rng.below(40) as usize;
            let input: Vec<Range<u64>> = (0..n)
                .map(|_| {
                    let s = rng.below(10_000);
                    s..s + rng.below(300)
                })
                .collect();
            let p = CoalesceParams {
                max_gap: rng.below(500),
                max_len: 1 + rng.below(4_000),
            };
            let out = coalesce(&input, p);
            for w in out.windows(2) {
                assert!(w[0].end <= w[1].start, "{out:?}");
            }
            for r in input.iter().filter(|r| !r.is_empty()) {
                assert!(out.iter().any(|o| o.start <= r.start && r.end <= o.end));
            }
            assert!(requested_bytes(&out) >= union_len(&input));
            // Trou nul et sans plafond : exactement l'union, sans contiguïté résiduelle.
            let exact = coalesce(&input, CoalesceParams::EXACT);
            assert!(exact.windows(2).all(|w| w[0].end < w[1].start));
        }
    }

    /// Sans plafond, le seuil `max_gap = coût d'une requête` atteint le coût
    /// minimal parmi tous les choix de fusion des trous (énumération).
    #[test]
    fn threshold_is_optimal_without_cap() {
        let mut rng = XorShift(0x0B7_1AA1);
        for _ in 0..300 {
            let n = 1 + rng.below(10) as usize;
            let mut disjoint = Vec::with_capacity(n);
            let mut at = 0;
            for _ in 0..n {
                at += 1 + rng.below(200);
                let len = 1 + rng.below(100);
                disjoint.push(at..at + len);
                at += len;
            }
            let g = rng.below(250);
            let got = request_cost(&coalesce(&disjoint, CoalesceParams::for_request_cost(g)), g);
            let mut best = u128::MAX;
            for mask in 0u32..(1 << (n - 1)) {
                let mut plan: Vec<Range<u64>> = vec![disjoint[0].clone()];
                for (i, r) in disjoint.iter().enumerate().skip(1) {
                    if mask & (1 << (i - 1)) != 0 {
                        plan.last_mut().unwrap().end = r.end;
                    } else {
                        plan.push(r.clone());
                    }
                }
                best = best.min(request_cost(&plan, g));
            }
            assert_eq!(got, best);
        }
    }
}
