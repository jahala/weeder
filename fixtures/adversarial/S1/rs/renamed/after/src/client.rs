pub struct Trainer;

impl Trainer {
    pub fn step(&self, kind: &str) -> String {
        if kind == "batch" {
            unimplemented!("Trainer takes no batch");
        }
        kind.trim().to_string()
    }
}
