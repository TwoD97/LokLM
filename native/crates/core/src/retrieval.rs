use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const MAX_TERMS: usize = 64;
#[cfg(any(feature = "storage", test))]
pub(crate) const PER_DOCUMENT: usize = 6;

pub(crate) fn lexical_terms(query: &str) -> impl Iterator<Item = &str> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() > 1)
        .take(MAX_TERMS)
}

/// v0.7.4 RetrievalService fanout, bounded by the native provider ceiling.
pub fn candidate_limit(top_k: usize) -> usize {
    top_k.saturating_mul(4).min(50)
}

/// Apply separately to each ordered search arm, before the global limit.
#[cfg(any(feature = "storage", test))]
#[derive(Default)]
pub(crate) struct CandidateCounts(BTreeMap<i64, usize>);

#[cfg(any(feature = "storage", test))]
impl CandidateCounts {
    pub(crate) fn admit(&mut self, document_id: i64) -> bool {
        let count = self.0.entry(document_id).or_default();
        if *count >= PER_DOCUMENT {
            return false;
        }
        *count += 1;
        true
    }
}

/// Equal provider scores retain fused relevance order, including when
/// only the first result survives the relevance floor.
pub fn sort_reranked<T>(hits: &mut [T], score: impl Fn(&T) -> f64) {
    hits.sort_by(|a, b| score(b).total_cmp(&score(a)));
}

/// Round-robin after relevance filtering. Use the first occurrence of each
/// document as the tie-breaker in every round.
pub fn diversify_by_document<T>(
    hits: Vec<T>,
    top_k: usize,
    document: impl Fn(&T) -> i64,
) -> Vec<T> {
    if hits.len() <= top_k {
        return hits;
    }
    let mut documents = BTreeMap::new();
    let mut ranked = hits
        .into_iter()
        .enumerate()
        .map(|(index, hit)| {
            let (first, count) = documents.entry(document(&hit)).or_insert((index, 0usize));
            *count += 1;
            ((*count, *first), hit)
        })
        .collect::<Vec<_>>();
    ranked.sort_unstable_by_key(|(key, _)| *key);
    ranked.into_iter().take(top_k).map(|(_, hit)| hit).collect()
}

/// Resolve packed passages or validated citations in their own order, even
/// when a pinned source also occurred in the search results.
pub fn resolve_sources<'a, T: 'a + Clone>(
    available: impl IntoIterator<Item = &'a T>,
    identity: impl Fn(&T) -> (i64, i64),
    passages: &[crate::qa::Passage],
) -> crate::Result<Vec<T>> {
    let mut indexed = BTreeMap::new();
    for source in available {
        indexed.entry(identity(source)).or_insert(source);
    }
    passages
        .iter()
        .map(|p| {
            indexed
                .remove(&(p.document_id, p.chunk_id))
                .cloned()
                .ok_or_else(|| crate::Error::Invalid("Missing or repeated source passage".into()))
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RankedHit {
    pub chunk_id: i64,
    pub score: f64,
}

/// Keep the v0.7.4 no-reranker floor on native cosine scores, never RRF
/// scores. Native Ask additionally requires at least one lexical anchor.
fn fallback_candidates(lexical: &[RankedHit], dense: &[RankedHit]) -> BTreeSet<i64> {
    if lexical.is_empty() {
        return BTreeSet::new();
    }
    lexical
        .iter()
        .chain(
            dense
                .iter()
                .filter(|h| h.score.is_finite() && h.score >= 0.25),
        )
        .map(|hit| hit.chunk_id)
        .collect()
}

/// Prepare both pools before loading source text. A failed reranker must
/// get the same eligible candidates as a disabled one, including backfills.
pub struct HybridCandidates {
    pub rerank: Vec<i64>,
    pub fallback: Vec<i64>,
}

pub fn hybrid_candidates(
    lexical: Vec<RankedHit>,
    dense: Vec<RankedHit>,
    limit: usize,
) -> HybridCandidates {
    variant_candidates(vec![(lexical, dense)], limit)
}

/// Each query contributes independent lexical and semantic votes. Apply the
/// cap only after fusion, retaining the native lexical gate on fallback.
pub fn variant_candidates(
    arms: Vec<(Vec<RankedHit>, Vec<RankedHit>)>,
    limit: usize,
) -> HybridCandidates {
    let mut lists = Vec::with_capacity(2 * arms.len());
    let mut eligible = BTreeSet::new();
    for (lexical, dense) in arms {
        eligible.extend(fallback_candidates(&lexical, &dense));
        lists.push((lexical, 1.0));
        lists.push((dense, 1.0));
    }
    let fused = fuse_rrf(&lists, usize::MAX);
    HybridCandidates {
        rerank: fused.iter().take(limit).map(|h| h.chunk_id).collect(),
        fallback: fused
            .iter()
            .map(|h| h.chunk_id)
            .filter(|id| eligible.contains(id))
            .take(limit)
            .collect(),
    }
}

/// Port of fuseRrfLists: one vote per list, sum sorted contributions before cap,
/// deterministic ID ties, never cap the intermediate accumulator.
pub fn fuse_rrf(lists: &[(Vec<RankedHit>, f64)], cap: usize) -> Vec<RankedHit> {
    let mut scores: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
    for (list, weight) in lists {
        if !weight.is_finite() || *weight < 0.0 {
            continue;
        }
        let mut seen = BTreeSet::new();
        for (i, hit) in list.iter().enumerate() {
            if seen.insert(hit.chunk_id) {
                scores
                    .entry(hit.chunk_id)
                    .or_default()
                    .push(weight / (60.0 + i as f64 + 1.0));
            }
        }
    }
    let mut out = scores
        .into_iter()
        .map(|(chunk_id, mut s)| {
            s.sort_by(f64::total_cmp);
            RankedHit {
                chunk_id,
                score: s.iter().sum(),
            }
        })
        .collect::<Vec<_>>();
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.chunk_id.cmp(&b.chunk_id))
    });
    out.truncate(cap);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::qa::{self, HistoryMessage, Passage, Role};

    #[test]
    fn large_library_caps_each_arm_before_global_selection() {
        let mut counts = CandidateCounts::default();
        let candidates = (0..256)
            .map(|chunk| (900, chunk))
            .chain((1..=128).map(|id| (id, 1000 + id)))
            .filter(|&(doc, _)| counts.admit(doc))
            .take(candidate_limit(8))
            .collect::<Vec<_>>();
        assert_eq!(candidates.len(), 32);
        assert_eq!(candidates[5], (900, 5));
        assert_eq!(candidates[6], (1, 1001));
        let selected = diversify_by_document(candidates, 8, |h| h.0);
        assert_eq!(selected[0], (900, 0));
        let expected = (1..=7).map(|id| (id, 1000 + id)).collect::<Vec<_>>();
        assert_eq!(&selected[1..], expected.as_slice());
        assert!(CandidateCounts::default().admit(900));
        assert_eq!(candidate_limit(usize::MAX), 50);
        assert_eq!(candidate_limit(0), 0);
    }

    #[test]
    fn both_document_requests_get_broad_selection_in_english_and_german() {
        use crate::query_router::top_k;
        let question = "When does the Dresden cargo arrive, and what is the weather forecast for Graz? Cite both documents.";
        assert_eq!(top_k(question, false), 8);
        assert_eq!(top_k("Belege das mit beiden Quellen.", false), 8);
        assert_eq!(top_k("What does the Riga archive hold, and how many? Cite its source.", false), 3);
    }

    #[test]
    fn reranker_ties_preserve_fusion_order_before_diversification() {
        let mut hits = [(90, 0.6), (81, 0.9), (3, 0.9), (1, 0.6)];
        sort_reranked(&mut hits, |h| h.1);
        assert_eq!(hits.map(|h| h.0), [81, 3, 90, 1]);
    }

    #[test]
    fn diversity_respects_first_seen_order_across_rounds_and_limits() {
        let hits = vec![(9, 1), (2, 2), (2, 3), (2, 4), (7, 5), (9, 6)];
        let select = |k| diversify_by_document(hits.clone(), k, |h| h.0);
        assert_eq!(select(5), [(9, 1), (2, 2), (7, 5), (9, 6), (2, 3)]);
        assert_eq!(select(6), hits);
        assert_eq!(select(1), [(9, 1)]);
        assert!(select(0).is_empty());
        assert!(diversify_by_document(Vec::<i64>::new(), 3, |id| *id).is_empty());
    }

    #[test]
    fn variants_fuse_before_cap_and_unanchored_arms_need_reranking() {
        let h = |chunk_id| RankedHit { chunk_id, score: 0.9 };
        let pools = variant_candidates(vec![
            (vec![h(8), h(9)], vec![]),
            (vec![h(7), h(9)], vec![]),
            (vec![], vec![h(1)]),
        ], 2);
        assert_eq!(pools.rerank, [9, 1]);
        assert_eq!(pools.fallback, [9, 7]);
    }

    #[test]
    fn hybrid_fallback_backfills_after_filtering_before_cap() {
        let hit = |chunk_id, score| RankedHit { chunk_id, score };
        let pools = hybrid_candidates(
            vec![hit(20, 0.01), hit(30, 0.01)],
            vec![hit(1, 0.1), hit(1, 0.1), hit(30, 0.1)],
            2,
        );
        assert_eq!(pools.rerank, [30, 1]);
        assert_eq!(pools.fallback, [30, 20]);
    }

    #[test]
    fn fallback_requires_lexical_anchor_and_uses_native_cosine() {
        let hit = |chunk_id, score| RankedHit { chunk_id, score };
        let lexical = [hit(99, 0.00001)];
        let dense = [hit(1, 0.249), hit(2, 0.25), hit(99, 0.0), hit(3, f64::NAN)];
        assert!(fallback_candidates(&[], &dense).is_empty());
        assert_eq!(fallback_candidates(&lexical, &dense), BTreeSet::from([2, 99]));
    }

    #[test]
    fn pinned_overlap_and_repeated_citations_resolve_in_mention_order() {
        let mut sources = (1..=100)
            .map(|id| Passage {
                document_id: id,
                chunk_id: id + 500,
                document_title: format!("Document {id}"),
                text: "Shared phrase".into(),
                heading_path: None,
                page_from: None,
                page_to: None,
                language: None,
                origin: None,
            })
            .collect::<Vec<_>>();
        sources.push(sources[1].clone());
        let key = |p: &Passage| (p.document_id, p.chunk_id);
        let offered = resolve_sources(&sources, key, &sources[..100]).unwrap();
        assert_eq!(offered.len(), 100);
        let answer = "A [doc:100, chunk:600] B [doc:2, chunk:502] C [doc:100, chunk:600]";
        let cited = qa::validate_citations(answer, &offered).unwrap();
        let resolved = resolve_sources(&offered, key, &cited).unwrap();
        assert_eq!(resolved, [sources[99].clone(), sources[1].clone()]);
        assert!(resolve_sources(&sources, key, &sources).is_err());
        let mut crossed = sources[1].clone();
        crossed.document_id = 100;
        assert!(resolve_sources(&sources, key, &[crossed]).is_err());
        assert!(resolve_sources(&sources, key, &[]).unwrap().is_empty());
    }

    #[test]
    fn scoped_follow_up_preserves_question_under_search_limits_and_revocation() {
        use crate::query_router::contextualize;
        let user = |content| HistoryMessage { role: Role::User, content };
        for long in ["ü".repeat(2048), "term ".repeat(64)] {
            let history = [user("Vienna".into()), user(long)];
            let result = contextualize(&history, "And cost?", |probe| {
                assert!(matches!(probe, "And cost?" | "Vienna And cost?"));
                Ok(if probe.starts_with("Vienna") { 4.0 } else { 1.0 })
            });
            assert_eq!(result.unwrap(), "Vienna And cost?");
            assert!(matches!(
                contextualize(&history, "And cost?", |_| Err(crate::Error::Revoked)),
                Err(crate::Error::Revoked)
            ));
        }
    }

    #[test]
    fn fusion_is_stable_and_deduplicates() {
        let h = |id| RankedHit {
            chunk_id: id,
            score: 0.0,
        };
        let a = (vec![h(1), h(1), h(2)], 1.0);
        let b = (vec![h(2), h(1)], 2.0);
        assert_eq!(fuse_rrf(&[a.clone(), b.clone()], 10), fuse_rrf(&[b, a], 10));
        assert_eq!(
            fuse_rrf(&[(vec![h(1), h(1)], 1.0)], 10)[0].score,
            1.0 / 61.0
        );
    }
}
