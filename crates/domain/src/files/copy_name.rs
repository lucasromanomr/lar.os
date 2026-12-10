//! Names for copies: "report copy.pdf", "report copy 2.pdf", like Finder.

/// The most copies of one name that will be tried before giving up.
const MAX_COPIES: u32 = 999;

/// The first free name for a copy of `name` in a folder: `name` itself when free, else
/// "stem copy.ext", "stem copy 2.ext"... `is_dir` keeps a folder's dots as part of its name.
/// `None` when all of them are taken.
pub fn free_copy_name(name: &str, is_dir: bool, taken: impl Fn(&str) -> bool) -> Option<String> {
    if !taken(name) {
        return Some(name.to_owned());
    }
    let (stem, ext) = split_extension(name, is_dir);
    (1..=MAX_COPIES)
        .map(|n| match n {
            1 => format!("{stem} copy{ext}"),
            n => format!("{stem} copy {n}{ext}"),
        })
        .find(|candidate| !taken(candidate))
}

/// `("photo", ".jpg")`; a leading dot (".bashrc") or a folder keeps the whole name as stem.
fn split_extension(name: &str, is_dir: bool) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && !is_dir => name.split_at(i),
        _ => (name, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken_of(names: &[&str]) -> impl Fn(&str) -> bool {
        let names: Vec<String> = names.iter().map(|s| (*s).to_owned()).collect();
        move |n| names.iter().any(|x| x == n)
    }

    #[test]
    fn keeps_a_free_name() {
        assert_eq!(
            free_copy_name("a.txt", false, taken_of(&[])).as_deref(),
            Some("a.txt")
        );
    }

    #[test]
    fn numbers_copies_before_the_extension() {
        let taken = taken_of(&["a.txt", "a copy.txt"]);
        assert_eq!(
            free_copy_name("a.txt", false, taken).as_deref(),
            Some("a copy 2.txt")
        );
        assert_eq!(
            free_copy_name("a.tar.gz", false, taken_of(&["a.tar.gz"])).as_deref(),
            Some("a.tar copy.gz")
        );
    }

    #[test]
    fn folders_and_dot_files_keep_their_dots() {
        assert_eq!(
            free_copy_name("v1.2", true, taken_of(&["v1.2"])).as_deref(),
            Some("v1.2 copy")
        );
        assert_eq!(
            free_copy_name(".env", false, taken_of(&[".env"])).as_deref(),
            Some(".env copy")
        );
    }

    #[test]
    fn gives_up_when_everything_is_taken() {
        assert_eq!(free_copy_name("a", false, |_| true), None);
    }
}
