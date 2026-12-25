pub struct LiteTrainer;

impl LiteTrainer {
    pub fn step(&self, kind: &str) -> String {
        if kind == "batch" {
            unimplemented!("LiteTrainer takes no batch");
        }
        kind.trim().to_string()
    }
}
