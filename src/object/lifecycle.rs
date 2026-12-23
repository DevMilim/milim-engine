use std::any::{Any, TypeId};

use crate::{
    core::{Context, EventApi, WorldApi},
    events::GlobalEvent,
    object::{Base, Component, GameObject, GameObjectBase},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeState {
    Created,
    Started,
    Freeing { started: bool },
    Destroyed,
}

impl LifeState {
    pub fn is_alive(self) -> bool {
        matches!(self, Self::Created | Self::Started)
    }
    pub fn is_started(self) -> bool {
        matches!(self, Self::Started)
    }
    pub fn is_freeing(self) -> bool {
        matches!(self, Self::Freeing { .. })
    }
    pub fn is_destroyed(self) -> bool {
        matches!(self, Self::Destroyed)
    }

    pub(crate) fn queue_free(&mut self) {
        *self = match *self {
            Self::Created => Self::Freeing { started: false },
            Self::Started => Self::Freeing { started: true },
            other => other,
        };
    }

    pub(crate) fn finish_start(&mut self) {
        *self = match *self {
            Self::Created => Self::Started,
            Self::Freeing { started: false } => Self::Freeing { started: true },
            other => other,
        };
    }

    pub(crate) fn begin_destroy(&mut self) -> Option<bool> {
        let started = match *self {
            Self::Created => false,
            Self::Started => true,
            Self::Freeing { started } => started,
            Self::Destroyed => return None,
        };
        *self = Self::Destroyed;
        Some(started)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Phase {
    Start,
    Update(f32),
    LateUpdate(f32),
    FixedUpdate(f32),
    /// o valor é o `blending`
    Draw(f32),
    Events,
    Destroy,
}

impl Phase {
    pub fn run_component<C: Component>(self, c: &mut C, ctx: &mut Context, base: &mut Base) {
        match self {
            Phase::Start => c.start(ctx, base),
            Phase::Update(dt) => c.update(ctx, base, dt),
            Phase::LateUpdate(dt) => c.late_update(ctx, base, dt),
            Phase::FixedUpdate(dt) => c.fixed_update(ctx, base, dt),
            Phase::Draw(blending) => c.draw(ctx, base, blending),
            Phase::Destroy => c.destroy(ctx, base),
            Phase::Events => {}
        }
    }

    pub fn run_hook<G: GameObject>(self, obj: &mut G, ctx: &mut Context) {
        match self {
            Phase::Start => obj.start(ctx),
            Phase::Update(dt) => obj.update(ctx, dt),
            Phase::LateUpdate(dt) => obj.late_update(ctx, dt),
            Phase::FixedUpdate(dt) => obj.fixed_update(ctx, dt),
            Phase::Draw(blending) => obj.draw(ctx, blending),
            Phase::Destroy => obj.destroy(ctx),
            Phase::Events => {}
        }
    }
}

pub trait Visit: GameObject + GameObjectBase + Sized {
    const CONNECTS: bool = false;
    const SUBSCRIPTIONS: &'static [fn() -> TypeId] = &[];

    fn each_component(&mut self, ctx: &mut Context, phase: Phase);
    fn each_child(&mut self, ctx: &mut Context, phase: Phase);

    fn on_targeted(&mut self, _ctx: &mut Context, _event: &dyn Any) {}
    fn on_broadcast(&mut self, _ctx: &mut Context, _event: &dyn Any) {}

    fn drive(&mut self, ctx: &mut Context, parent: &Base, phase: Phase) {
        match phase {
            Phase::Start => start(self, ctx, parent),

            Phase::Update(_) | Phase::LateUpdate(_) | Phase::FixedUpdate(_) => {
                if !prepare(self, ctx, parent) {
                    return;
                }
                self.each_component(ctx, phase);
                phase.run_hook(self, ctx);
                self.each_child(ctx, phase);
            }

            Phase::Draw(_) => {
                if !self.base().life().is_started() {
                    return;
                }
                apply_transform(self, parent);
                phase.run_hook(self, ctx);
                self.each_component(ctx, phase);
                self.each_child(ctx, phase);
            }

            Phase::Events => events(self, ctx),

            Phase::Destroy => destroy(self, ctx),
        }
    }
}

fn apply_transform<T: GameObjectBase>(obj: &mut T, parent: &Base) {
    let base = obj.base_mut();
    let inherit = !base.top_level;
    base.transform.apply_parent(&parent.transform, inherit);
}

fn start<T: Visit>(obj: &mut T, ctx: &mut Context, parent: &Base) {
    if !matches!(obj.base().life(), LifeState::Created) {
        return;
    }
    let id = obj.base().id;
    obj.base_mut().parent = Some(parent.id);
    apply_transform(obj, parent);

    ctx.start_object(id);
    if T::CONNECTS {
        ctx.register_connect(id);
    }
    if !T::SUBSCRIPTIONS.is_empty() {
        let types: Vec<TypeId> = T::SUBSCRIPTIONS.iter().map(|ty| ty()).collect();
        ctx.register_subscriptions(id, &types);
    }

    obj.each_component(ctx, Phase::Start);
    Phase::Start.run_hook(obj, ctx);
    obj.each_child(ctx, Phase::Start);

    obj.base_mut().life_mut().finish_start();
}

fn prepare<T: Visit>(obj: &mut T, ctx: &mut Context, parent: &Base) -> bool {
    match obj.base().life() {
        LifeState::Created => {
            start(obj, ctx, parent);
            obj.base().life().is_started()
        }
        LifeState::Started => {
            apply_transform(obj, parent);
            true
        }
        LifeState::Freeing { .. } => {
            destroy(obj, ctx);
            false
        }
        LifeState::Destroyed => false,
    }
}

fn destroy<T: Visit>(obj: &mut T, ctx: &mut Context) {
    let Some(started) = obj.base_mut().life_mut().begin_destroy() else {
        return;
    };
    if !started {
        return;
    }
    let id = obj.base().id;

    obj.each_child(ctx, Phase::Destroy);
    Phase::Destroy.run_hook(obj, ctx);
    obj.each_component(ctx, Phase::Destroy);

    if !T::SUBSCRIPTIONS.is_empty() {
        let types: Vec<TypeId> = T::SUBSCRIPTIONS.iter().map(|ty| ty()).collect();
        ctx.unregister_subscriptions(id, &types);
    }
    ctx.destroy_object(id);
}

fn events<T: Visit>(obj: &mut T, ctx: &mut Context) {
    if !obj.base().life().is_alive() {
        return;
    }
    let id = obj.base().id;

    if T::CONNECTS {
        if let Some(mailbox) = ctx.take_mailbox(id) {
            for event in mailbox {
                if let GlobalEvent::Targeted(_, payload) = event {
                    obj.on_targeted(ctx, &*payload);
                }
            }
        }
    }

    for ty in T::SUBSCRIPTIONS {
        let buf = ctx.poll_broadcasts(id, ty());
        for payload in &buf {
            obj.on_broadcast(ctx, &**payload);
        }
        ctx.recycle_broadcast_buffer(buf);
    }

    obj.each_child(ctx, Phase::Events);
}
