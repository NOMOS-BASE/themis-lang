pub fn ws_token_count(text: &str) -> i64 {
    let mut count = 0i64;
    let mut in_token = false;
    for ch in text.chars() {
        if matches!(ch, ' ' | '\t' | '\n' | '\r') {
            in_token = false;
        } else if !in_token {
            in_token = true;
            count += 1;
        }
    }
    count
}

pub fn round6(numerator: i64, denominator: i64) -> f64 {
    if denominator == 0 {
        return 0.0;
    }
    ((numerator as f64 / denominator as f64) * 1_000_000.0).round_ties_even() / 1_000_000.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct Aggregate {
    pub numerator: i64,
    pub denominator: i64,
    pub value: f64,
}

pub fn aggregate(numerator: i64, denominator: i64) -> Aggregate {
    Aggregate {
        numerator,
        denominator,
        value: round6(numerator, denominator),
    }
}
