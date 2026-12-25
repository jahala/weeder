#[derive(PartialEq)]
pub enum Kind {
    Query,
    TODO,
}

/// A statement with no kind of its own becomes a TODO and stays in the list.
pub fn kind(text: &str) -> Kind {
    if text.starts_with("select") { Kind::Query } else { Kind::TODO }
}

/// Whether a kind (Query, TODO) is one the reader knows. Only `TODO:` is not.
pub fn known(found: &Kind) -> bool {
    *found != Kind::TODO
}
