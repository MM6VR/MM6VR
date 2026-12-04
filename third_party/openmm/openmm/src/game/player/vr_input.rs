//! Native Valve Index gameplay actions.
use bevy::prelude::*;
use bevy_xr_utils::actions::{
    ActionType, ActiveSet, XRUtilsAction, XRUtilsActionSet, XRUtilsActionState,
    XRUtilsBinding,
};

#[derive(Resource, Default, Debug, Clone, Copy)]
pub(crate) struct IndexControllerInput {
    pub(crate) move_axis: Vec2,
    pub(crate) turn_axis: Vec2,
    pub(crate) run_just_pressed: bool,
    pub(crate) jump_just_pressed: bool,
    pub(crate) interact_just_pressed: bool,
}

#[derive(Component, Clone, Copy)]
pub(crate) enum IndexAction {
    Move,
    Turn,
    Run,
    Jump,
    Interact,
}

fn spawn_action(
    commands: &mut Commands,
    set: Entity,
    name: &'static str,
    localized: &'static str,
    kind: ActionType,
    marker: IndexAction,
    binding_path: &'static str,
) {
    let action = commands.spawn((
        XRUtilsAction {
            action_name: name.into(),
            localized_name: localized.into(),
            action_type: kind,
        },
        marker,
    )).id();

    let binding = commands.spawn(XRUtilsBinding {
        profile: "/interaction_profiles/valve/index_controller".into(),
        binding: binding_path.into(),
    }).id();

    commands.entity(action).add_child(binding);
    commands.entity(set).add_child(action);
}

pub(crate) fn create_index_actions(mut commands: Commands) {
    let set = commands.spawn((
        XRUtilsActionSet {
            name: "mm6_index_gameplay".into(),
            pretty_name: "MM6 Index Gameplay".into(),
            priority: 1,
        },
        ActiveSet,
    )).id();

    spawn_action(&mut commands, set, "move", "Move", ActionType::Vector,
        IndexAction::Move, "/user/hand/left/input/thumbstick");
    spawn_action(&mut commands, set, "turn", "Turn", ActionType::Vector,
        IndexAction::Turn, "/user/hand/right/input/thumbstick");
    spawn_action(&mut commands, set, "run", "Toggle Run", ActionType::Bool,
        IndexAction::Run, "/user/hand/left/input/thumbstick/click");
    spawn_action(&mut commands, set, "jump", "Jump", ActionType::Bool,
        IndexAction::Jump, "/user/hand/right/input/b/click");
    spawn_action(&mut commands, set, "interact", "Interact", ActionType::Bool,
        IndexAction::Interact, "/user/hand/right/input/a/click");
}

pub(crate) fn read_index_actions(
    actions: Query<(&IndexAction, &XRUtilsActionState)>,
    mut input: ResMut<IndexControllerInput>,
) {
    *input = IndexControllerInput::default();

    for (kind, state) in &actions {
        match (kind, state) {
            (IndexAction::Move, XRUtilsActionState::Vector(value)) if value.is_active => {
                input.move_axis = Vec2::new(value.current_state[0], value.current_state[1]);
            }
            (IndexAction::Turn, XRUtilsActionState::Vector(value)) if value.is_active => {
                input.turn_axis = Vec2::new(value.current_state[0], value.current_state[1]);
            }
            (IndexAction::Run, XRUtilsActionState::Bool(value)) if value.is_active => {
                input.run_just_pressed = value.current_state && value.changed_since_last_sync;
            }
            (IndexAction::Jump, XRUtilsActionState::Bool(value)) if value.is_active => {
                input.jump_just_pressed = value.current_state && value.changed_since_last_sync;
            }
            (IndexAction::Interact, XRUtilsActionState::Bool(value)) if value.is_active => {
                input.interact_just_pressed = value.current_state && value.changed_since_last_sync;
            }
            _ => {}
        }
    }
}

