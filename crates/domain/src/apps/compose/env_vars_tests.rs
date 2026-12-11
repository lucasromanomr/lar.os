use super::*;

const FILE: &str = "services:
  web:
    image: x
    environment:
      TOKEN: ''
      JWT_SECRET:
      EMAIL: $MYJD_EMAIL
      KEY: ${OPENAI_TOKEN}
      LEVEL: ${LEVEL:-info}
      PRICE: a$$b
      PORT: 80
    x-casaos:
      envs:
        - container: TOKEN
          description: {en_US: Access token, pt_BR: Token de acesso}
  worker:
    image: x
    environment: ['KEY=${OPENAI_TOKEN}', 'BARE', 'PORT=81']
";

fn vars() -> Vec<EnvVar> {
    ComposeFile::parse(FILE).unwrap().env_vars()
}

fn find<'a>(all: &'a [EnvVar], name: &str, value: &str) -> &'a EnvVar {
    all.iter().find(|v| v.name == name && v.value == value).unwrap()
}

#[test]
fn tells_what_needs_a_value() {
    let all = vars();
    assert_eq!(find(&all, "TOKEN", "").need, EnvNeed::Missing);
    assert_eq!(find(&all, "JWT_SECRET", "").need, EnvNeed::Generated);
    assert_eq!(find(&all, "EMAIL", "").need, EnvNeed::Missing);
    assert_eq!(find(&all, "LEVEL", "${LEVEL:-info}").need, EnvNeed::Set);
    assert_eq!(find(&all, "PRICE", "a$b").need, EnvNeed::Set);
    assert_eq!(find(&all, "BARE", "").need, EnvNeed::Missing);
}

#[test]
fn lists_a_shared_variable_once() {
    let all = vars();
    assert_eq!(find(&all, "KEY", "").services, ["web", "worker"]);
    assert_eq!(find(&all, "PORT", "80").services, ["web"]);
    assert_eq!(find(&all, "PORT", "81").services, ["worker"]);
    assert_eq!(all.len(), 9);
}

#[test]
fn keeps_the_catalog_description() {
    let all = vars();
    let token = find(&all, "TOKEN", "");
    assert_eq!(token.description.en, "Access token");
    assert_eq!(token.description.pt_br.as_deref(), Some("Token de acesso"));
    assert_eq!(find(&all, "EMAIL", "").description, LocalizedText::default());
}

#[test]
fn finds_undefined_references() {
    for raw in ["$A", "x${A}y", "${A:?required}", "$$x $B"] {
        assert!(names_undefined(raw), "{raw}");
    }
    for raw in ["plain", "$$A", "${A:-x}", "${A-x}", "${A:+y}", "cost $5", "a$"] {
        assert!(!names_undefined(raw), "{raw}");
    }
}

#[test]
fn debug_hides_values() {
    let shown = format!("{:?}", find(&vars(), "PRICE", "a$b"));
    assert!(!shown.contains("a$b"), "{shown}");
}
