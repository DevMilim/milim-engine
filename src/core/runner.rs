use crate::core::App;

pub trait Runner {
    type Err;
    fn run(self, app: App) -> Result<(), Self::Err>;
}
