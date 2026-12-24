#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub id: u32,
    pub total: u32,
    pub lines: Vec<String>,
}

pub fn order(id: u32) -> Order {
    Order {
        id,
        total: id * 2,
        lines: vec!["tea".to_string(), "rice".to_string()],
    }
}

pub fn parse(input: &str) -> Option<u32> {
    input.parse().ok()
}
