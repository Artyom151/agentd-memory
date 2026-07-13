//! TF-IDF vector search.
//!
//! This is not neural embeddings — it's classic bag-of-words TF-IDF with
//! cosine similarity, computed at query time over the whole corpus. It's
//! offline, dependency-free, and a real step up from raw keyword overlap:
//! it downweights common words and rewards notes that share rare, meaningful
//! terms with the query. Swap in a real embedding model later if the corpus
//! grows large enough that semantic (not just lexical) matching matters.

use std::collections::HashMap;

pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(|w| w.to_string())
        .collect()
}

fn term_freq(tokens: &[String]) -> HashMap<&str, f64> {
    let mut tf: HashMap<&str, f64> = HashMap::new();
    for t in tokens {
        *tf.entry(t.as_str()).or_insert(0.0) += 1.0;
    }
    let len = tokens.len().max(1) as f64;
    for v in tf.values_mut() {
        *v /= len;
    }
    tf
}

/// Inverse document frequency across the corpus (query included as a virtual doc
/// is not necessary — IDF is computed from stored notes only).
fn inverse_doc_freq<'a>(docs: &'a [Vec<String>]) -> HashMap<&'a str, f64> {
    let n = docs.len().max(1) as f64;
    let mut doc_count: HashMap<&str, usize> = HashMap::new();
    for doc in docs {
        let mut seen: Vec<&str> = doc.iter().map(|s| s.as_str()).collect();
        seen.sort_unstable();
        seen.dedup();
        for term in seen {
            *doc_count.entry(term).or_insert(0) += 1;
        }
    }
    doc_count
        .into_iter()
        .map(|(term, count)| (term, (n / count as f64).ln() + 1.0))
        .collect()
}

fn tfidf_vector<'a>(tf: &HashMap<&'a str, f64>, idf: &HashMap<&'a str, f64>) -> HashMap<&'a str, f64> {
    tf.iter()
        .map(|(term, freq)| {
            let weight = idf.get(term).copied().unwrap_or(1.0);
            (*term, freq * weight)
        })
        .collect()
}

fn cosine_similarity(a: &HashMap<&str, f64>, b: &HashMap<&str, f64>) -> f64 {
    let mut dot = 0.0;
    for (term, a_weight) in a {
        if let Some(b_weight) = b.get(term) {
            dot += a_weight * b_weight;
        }
    }
    let norm_a: f64 = a.values().map(|v| v * v).sum::<f64>().sqrt();
    let norm_b: f64 = b.values().map(|v| v * v).sum::<f64>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}

/// Scores every document in `corpus` against `query`, returning cosine
/// similarity in the same order as `corpus`.
pub fn score_corpus(query: &str, corpus: &[String]) -> Vec<f64> {
    let query_tokens = tokenize(query);
    let doc_tokens: Vec<Vec<String>> = corpus.iter().map(|d| tokenize(d)).collect();

    // Build IDF from the corpus plus the query itself, so query-only terms
    // still contribute their (max) weight instead of being dropped.
    let mut idf_docs = doc_tokens.clone();
    idf_docs.push(query_tokens.clone());
    let idf = inverse_doc_freq(&idf_docs);

    let query_tf = term_freq(&query_tokens);
    let query_vec = tfidf_vector(&query_tf, &idf);

    doc_tokens
        .iter()
        .map(|tokens| {
            let tf = term_freq(tokens);
            let vec = tfidf_vector(&tf, &idf);
            cosine_similarity(&query_vec, &vec)
        })
        .collect()
}
