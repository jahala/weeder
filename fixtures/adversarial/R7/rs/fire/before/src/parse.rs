use crate::text::trim;

pub fn parse(line: &str) -> Vec<String> {
    trim(line).split(',').map(str::to_string).collect()
}
