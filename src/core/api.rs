use std::{
    any::{Any, TypeId},
    sync::Arc,
};

use crate::{
    events::GlobalEvent,
    object::{GameObject, GameObjectDispatch, Id},
    resources::Query,
};

pub trait EngineApi: CoreApi + WorldApi + SceneApi + EventApi {}

pub trait CoreApi {
    fn register_service<T: 'static>(&mut self, id: Id);
    fn service_id<T: 'static>(&self) -> Option<Id>;
    fn set_resource<T: 'static>(&mut self, value: T);
    fn get_resource<T: 'static>(&self) -> Option<&T>;
    fn get_resource_mut<T: 'static>(&mut self) -> Option<&mut T>;
    fn require_resource_mut<T: 'static>(&mut self) -> &mut T;
    fn require_resource<T: 'static>(&self) -> &T;
    fn query<Q: Query>(&mut self) -> Option<Q::Refs<'_>>;
    fn query_require<Q: Query>(&mut self) -> Q::Refs<'_>;
    fn remove_resource<T: 'static>(&mut self);
}

pub trait WorldApi {
    fn spawn<T: GameObject + Send + 'static>(&mut self, obj: T);
    #[doc(hidden)]
    fn start_object(&mut self, id: Id);
    #[doc(hidden)]
    fn clear_live_ids(&mut self);
    #[doc(hidden)]
    fn destroy_object(&mut self, id: Id);
}

pub trait EventApi {
    fn send<T: Send + 'static>(&mut self, id: Id, message: T);
    fn send_boxed_any(&mut self, id: Id, message: Box<dyn Any + Send + 'static>);
    fn emit<T: Send + Sync + 'static>(&mut self, event: T);
    fn send_service<T: 'static, E: Send + 'static>(&mut self, event: E);
    #[doc(hidden)]
    fn take_mailbox(&mut self, id: Id) -> Option<Vec<GlobalEvent>>;
    #[doc(hidden)]
    fn register_subscriptions(&mut self, id: Id, types: &[TypeId]);
    #[doc(hidden)]
    fn unregister_subscriptions(&mut self, id: Id, types: &[TypeId]);
    #[doc(hidden)]
    fn register_connect(&mut self, id: Id);
    #[doc(hidden)]
    fn poll_broadcasts(
        &mut self,
        id: Id,
        type_id: TypeId,
    ) -> Vec<Arc<dyn Any + Send + Sync + 'static>>;
    #[doc(hidden)]
    fn recycle_broadcast_buffer(&mut self, buf: Vec<Arc<dyn Any + Send + Sync + 'static>>);
}
pub trait SceneApi {
    fn push_scene<T: GameObject + GameObjectDispatch + 'static>(&mut self, scene: T);
    fn change_scene<T: GameObject + GameObjectDispatch + 'static>(&mut self, scene: T);
    fn pop_scene(&mut self);
    fn clear_scene(&mut self);
}
