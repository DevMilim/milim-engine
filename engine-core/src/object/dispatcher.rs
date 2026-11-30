use crate::{
    core::Context,
    object::{Base, GameObjectBase, Phase, Pool, Slot},
};

pub trait GameObjectDispatch {
    fn dispatch(&mut self, ctx: &mut Context, parent: &Base, phase: Phase);
}
impl<T: GameObjectDispatch + GameObjectBase> GameObjectDispatch for Pool<T> {
    fn dispatch(&mut self, ctx: &mut Context, parent: &Base, phase: Phase) {
        match phase {
            Phase::Start | Phase::Update(_) | Phase::LateUpdate(_) | Phase::FixedUpdate(_) => {
                self.items.retain_mut(|obj| {
                    obj.dispatch(ctx, parent, phase);
                    if obj.is_pending_removal() {
                        obj.dispatch(ctx, parent, Phase::Destroy);
                        return false;
                    }
                    true
                });
            }
            Phase::Draw(_) | Phase::Events | Phase::Destroy => {
                for obj in self.iter_mut() {
                    obj.dispatch(ctx, parent, phase);
                }
            }
        }
    }
}
impl<T: GameObjectDispatch + GameObjectBase> GameObjectDispatch for Slot<T> {
    fn dispatch(&mut self, ctx: &mut Context, parent: &Base, phase: Phase) {
        match phase {
            Phase::Start | Phase::Update(_) | Phase::LateUpdate(_) | Phase::FixedUpdate(_) => {
                let Some(obj) = self.inner.as_mut() else {
                    return;
                };
                obj.dispatch(ctx, parent, phase);
                if obj.is_pending_removal() {
                    obj.dispatch(ctx, parent, Phase::Destroy);
                    self.inner = None;
                }
            }
            Phase::Draw(_) | Phase::Events => {
                if let Some(obj) = self.inner.as_mut() {
                    obj.dispatch(ctx, parent, phase);
                }
            }
            Phase::Destroy => {
                if let Some(mut obj) = self.inner.take() {
                    obj.dispatch(ctx, parent, phase);
                }
            }
        }
    }
}

impl<T: GameObjectBase> Slot<T> {
    pub fn is_pending_removal(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|obj| obj.is_pending_removal())
    }
}
pub struct EmptyGlobals;

impl GameObjectDispatch for EmptyGlobals {
    fn dispatch(&mut self, _ctx: &mut Context, _parent: &Base, _phase: Phase) {}
}
