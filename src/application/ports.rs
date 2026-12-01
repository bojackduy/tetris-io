pub trait ConfigPort<C> {
    type Error;

    fn load_config(&self) -> Result<Option<C>, Self::Error>;
    fn save_config(&self, config: &C) -> Result<(), Self::Error>;
}

pub trait HighScorePort<S> {
    type Error;

    fn insert_high_score(&self, score: &S) -> Result<(), Self::Error>;
    fn fetch_high_scores(&self, limit: usize) -> Result<Vec<S>, Self::Error>;
}
