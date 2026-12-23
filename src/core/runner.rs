use crate::{core::App, object::GameObjectDispatch};

pub trait Runner {
    type Err;
    fn run<P>(self, app: App<P>) -> Result<(), Self::Err>
    where
        P: GameObjectDispatch;
}
