//! Use case: answer a Let's Encrypt HTTP-01 check.

use super::Http01Tokens;

/// Use case: what to answer at `/.well-known/acme-challenge/<token>` on port 80.
/// Unknown tokens get nothing, so the route reveals nothing.
#[derive(Debug, Clone)]
pub struct AnswerHttpChallenge {
    tokens: Http01Tokens,
}

impl AnswerHttpChallenge {
    pub fn new(tokens: Http01Tokens) -> Self {
        Self { tokens }
    }

    pub fn execute(&self, token: &str) -> Option<String> {
        self.tokens.answer(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_only_pending_tokens() {
        let tokens = Http01Tokens::default();
        let answer = AnswerHttpChallenge::new(tokens.clone());
        assert_eq!(answer.execute("t"), None);
        tokens.insert("t", "t.key");
        assert_eq!(answer.execute("t").as_deref(), Some("t.key"));
        tokens.remove("t");
        assert_eq!(answer.execute("t"), None);
    }
}
