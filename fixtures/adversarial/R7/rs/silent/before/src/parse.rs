mod split;

pub fn parse(line: &str) -> Vec<&str> {
    split::split(line)
}
