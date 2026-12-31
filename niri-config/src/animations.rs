use knuffel::errors::DecodeError;
use knuffel::Decode as _;

use crate::utils::{expect_only_children, parse_arg_node, MergeWith};
use crate::FloatOrInt;

#[derive(Debug, Clone, PartialEq)]
pub struct Animations {
    pub off: bool,
    pub slowdown: f64,
    pub workspace_switch: WorkspaceSwitchAnim,
    pub window_open: WindowOpenAnim,
    pub window_close: WindowCloseAnim,
    pub horizontal_view_movement: HorizontalViewMovementAnim,
    pub window_movement: WindowMovementAnim,
    pub window_resize: WindowResizeAnim,
    pub config_notification_open_close: ConfigNotificationOpenCloseAnim,
    pub exit_confirmation_open_close: ExitConfirmationOpenCloseAnim,
    pub screenshot_ui_open: ScreenshotUiOpenAnim,
    pub overview_open_close: OverviewOpenCloseAnim,
    pub recent_windows_close: RecentWindowsCloseAnim,
}

impl Default for Animations {
    fn default() -> Self {
        Self {
            off: false,
            slowdown: 1.,
            workspace_switch: Default::default(),
            horizontal_view_movement: Default::default(),
            window_movement: Default::default(),
            window_open: Default::default(),
            window_close: Default::default(),
            window_resize: Default::default(),
            config_notification_open_close: Default::default(),
            exit_confirmation_open_close: Default::default(),
            screenshot_ui_open: Default::default(),
            overview_open_close: Default::default(),
            recent_windows_close: Default::default(),
        }
    }
}

#[derive(knuffel::Decode, Debug, Clone, PartialEq)]
pub struct AnimationsPart {
    #[knuffel(child)]
    pub off: bool,
    #[knuffel(child)]
    pub on: bool,
    #[knuffel(child, unwrap(argument))]
    pub slowdown: Option<FloatOrInt<0, { i32::MAX }>>,
    #[knuffel(child)]
    pub workspace_switch: Option<WorkspaceSwitchAnim>,
    #[knuffel(child)]
    pub window_open: Option<WindowOpenAnim>,
    #[knuffel(child)]
    pub window_close: Option<WindowCloseAnim>,
    #[knuffel(child)]
    pub horizontal_view_movement: Option<HorizontalViewMovementAnim>,
    #[knuffel(child)]
    pub window_movement: Option<WindowMovementAnim>,
    #[knuffel(child)]
    pub window_resize: Option<WindowResizeAnim>,
    #[knuffel(child)]
    pub config_notification_open_close: Option<ConfigNotificationOpenCloseAnim>,
    #[knuffel(child)]
    pub exit_confirmation_open_close: Option<ExitConfirmationOpenCloseAnim>,
    #[knuffel(child)]
    pub screenshot_ui_open: Option<ScreenshotUiOpenAnim>,
    #[knuffel(child)]
    pub overview_open_close: Option<OverviewOpenCloseAnim>,
    #[knuffel(child)]
    pub recent_windows_close: Option<RecentWindowsCloseAnim>,
}

impl MergeWith<AnimationsPart> for Animations {
    fn merge_with(&mut self, part: &AnimationsPart) {
        self.off |= part.off;
        if part.on {
            self.off = false;
        }

        merge!((self, part), slowdown);

        // Animation properties are fairly tied together, except maybe `off`. So let's just save
        // ourselves the work and not merge within individual animations.
        merge_clone!(
            (self, part),
            workspace_switch,
            window_open,
            window_close,
            horizontal_view_movement,
            window_movement,
            window_resize,
            config_notification_open_close,
            exit_confirmation_open_close,
            screenshot_ui_open,
            overview_open_close,
            recent_windows_close,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation {
    pub off: bool,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Easing(EasingParams),
    Spring(SpringParams),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasingParams {
    pub duration_ms: u32,
    pub curve: Curve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Linear,
    EaseOutQuad,
    EaseOutCubic,
    EaseOutExpo,
    EaseInQuad,
    EaseInCubic,
    EaseInOutCubic,
    CubicBezier(f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub damping_ratio: f64,
    pub stiffness: u32,
    pub epsilon: f64,
}

/// Workspace switch animation, with an optional timeline for the two workspaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspaceSwitchAnim(pub Animation, pub Option<SwitchTimeline>);

impl Default for WorkspaceSwitchAnim {
    fn default() -> Self {
        Self(
            Animation {
                off: false,
                kind: Kind::Spring(SpringParams {
                    damping_ratio: 1.,
                    stiffness: 1000,
                    epsilon: 0.0001,
                }),
            },
            None,
        )
    }
}

/// Separate timing and transforms for the workspace being left and the one being switched to.
///
/// Written for switching down (to the workspace below); mirrored vertically when switching up,
/// unless `flip-going-up false`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchTimeline {
    pub duration_ms: u32,
    /// Camera distance for tilts, in screen sizes (larger = flatter).
    pub perspective: f64,
    pub flip_going_up: bool,
    pub outgoing: SwitchTrack,
    pub incoming: SwitchTrack,
}

/// What one workspace does during a switch: each property goes from its first value to its
/// second over `start..end` (fractions of the switch duration), shaped by `curve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchTrack {
    pub start: f64,
    pub end: f64,
    pub curve: Curve,
    /// Offset in screen widths.
    pub move_x: (f64, f64),
    /// Offset in screen heights.
    pub move_y: (f64, f64),
    pub scale: (f64, f64),
    /// Extra horizontal / vertical scale on top of `scale` (squeeze or stretch).
    pub scale_x: (f64, f64),
    pub scale_y: (f64, f64),
    pub opacity: (f64, f64),
    /// Logical pixels.
    pub corner_radius: (f64, f64),
    /// Degrees around the horizontal axis (positive: the top edge leans away).
    pub tilt_x: (f64, f64),
    /// Degrees around the vertical axis (positive: the right edge leans away).
    pub tilt_y: (f64, f64),
    /// Fractions of the workspace cut off each side.
    pub crop_top: (f64, f64),
    pub crop_bottom: (f64, f64),
    pub crop_left: (f64, f64),
    pub crop_right: (f64, f64),
    pub on_top: bool,
}

impl SwitchTrack {
    pub fn outgoing() -> Self {
        Self {
            start: 0.,
            end: 1.,
            curve: Curve::EaseOutCubic,
            move_x: (0., 0.),
            move_y: (0., -1.),
            scale: (1., 1.),
            scale_x: (1., 1.),
            scale_y: (1., 1.),
            opacity: (1., 1.),
            corner_radius: (0., 0.),
            tilt_x: (0., 0.),
            tilt_y: (0., 0.),
            crop_top: (0., 0.),
            crop_bottom: (0., 0.),
            crop_left: (0., 0.),
            crop_right: (0., 0.),
            on_top: false,
        }
    }

    pub fn incoming() -> Self {
        Self {
            move_y: (1., 0.),
            on_top: true,
            ..Self::outgoing()
        }
    }

    /// Whether this track needs the workspace drawn to a texture first (fade, rounding, tilt).
    pub fn needs_texture(&self) -> bool {
        let not = |v: (f64, f64), x: f64| v.0 != x || v.1 != x;
        not(self.opacity, 1.)
            || not(self.scale_x, 1.)
            || not(self.scale_y, 1.)
            || not(self.corner_radius, 0.)
            || not(self.tilt_x, 0.)
            || not(self.tilt_y, 0.)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowOpenAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowOpenAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Easing(EasingParams {
                    duration_ms: 150,
                    curve: Curve::EaseOutExpo,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowCloseAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowCloseAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Easing(EasingParams {
                    duration_ms: 150,
                    curve: Curve::EaseOutQuad,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizontalViewMovementAnim(pub Animation);

impl Default for HorizontalViewMovementAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMovementAnim(pub Animation);

impl Default for WindowMovementAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowResizeAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowResizeAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Spring(SpringParams {
                    damping_ratio: 1.,
                    stiffness: 800,
                    epsilon: 0.0001,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConfigNotificationOpenCloseAnim(pub Animation);

impl Default for ConfigNotificationOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 0.6,
                stiffness: 1000,
                epsilon: 0.001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExitConfirmationOpenCloseAnim(pub Animation);

impl Default for ExitConfirmationOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 0.6,
                stiffness: 500,
                epsilon: 0.01,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenshotUiOpenAnim(pub Animation);

impl Default for ScreenshotUiOpenAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Easing(EasingParams {
                duration_ms: 200,
                curve: Curve::EaseOutQuad,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverviewOpenCloseAnim(pub Animation);

impl Default for OverviewOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecentWindowsCloseAnim(pub Animation);

impl Default for RecentWindowsCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.001,
            }),
        })
    }
}

impl<S> knuffel::Decode<S> for WorkspaceSwitchAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        let mut perspective = None;
        let mut flip_going_up = None;
        let mut outgoing = None;
        let mut incoming = None;
        let anim = Animation::decode_node(node, ctx, default, |child, ctx| {
            match &**child.node_name {
                "perspective" => {
                    let v: FloatOrInt<0, { i32::MAX }> =
                        parse_arg_node("perspective", child, ctx)?;
                    perspective = Some(v.0);
                }
                "flip-going-up" => {
                    flip_going_up = Some(parse_arg_node("flip-going-up", child, ctx)?);
                }
                "outgoing" => outgoing = Some(decode_track(child, ctx, SwitchTrack::outgoing())?),
                "incoming" => incoming = Some(decode_track(child, ctx, SwitchTrack::incoming())?),
                _ => return Ok(false),
            }
            Ok(true)
        })?;

        let timeline = if outgoing.is_some() || incoming.is_some() {
            let duration_ms = match anim.kind {
                Kind::Easing(p) => p.duration_ms,
                Kind::Spring(_) => 300,
            };
            Some(SwitchTimeline {
                duration_ms,
                perspective: perspective.unwrap_or(1.5),
                flip_going_up: flip_going_up.unwrap_or(true),
                outgoing: outgoing.unwrap_or_else(SwitchTrack::outgoing),
                incoming: incoming.unwrap_or_else(SwitchTrack::incoming),
            })
        } else {
            None
        };

        Ok(Self(anim, timeline))
    }
}

fn decode_track<S: knuffel::traits::ErrorSpan>(
    node: &knuffel::ast::SpannedNode<S>,
    ctx: &mut knuffel::decode::Context<S>,
    mut track: SwitchTrack,
) -> Result<SwitchTrack, DecodeError<S>> {
    expect_only_children(node, ctx);

    for child in node.children() {
        let name = &**child.node_name;
        match name {
            "start" | "end" => {
                let v: FloatOrInt<0, 1> = parse_arg_node(name, child, ctx)?;
                if name == "start" {
                    track.start = v.0;
                } else {
                    track.end = v.0;
                }
            }
            "curve" => {
                if let Some(curve) = decode_curve(child, ctx)? {
                    track.curve = curve;
                }
            }
            "on-top" => track.on_top = parse_arg_node("on-top", child, ctx)?,
            _ => {
                let slot = match name {
                    "move-x" => &mut track.move_x,
                    "move-y" => &mut track.move_y,
                    "scale" => &mut track.scale,
                    "scale-x" => &mut track.scale_x,
                    "scale-y" => &mut track.scale_y,
                    "opacity" => &mut track.opacity,
                    "corner-radius" => &mut track.corner_radius,
                    "tilt-x" => &mut track.tilt_x,
                    "tilt-y" => &mut track.tilt_y,
                    "crop-top" => &mut track.crop_top,
                    "crop-bottom" => &mut track.crop_bottom,
                    "crop-left" => &mut track.crop_left,
                    "crop-right" => &mut track.crop_right,
                    _ => {
                        ctx.emit_error(DecodeError::unexpected(
                            child,
                            "node",
                            format!("unexpected node `{}`", name.escape_default()),
                        ));
                        continue;
                    }
                };
                *slot = decode_pair(child, ctx)?;
            }
        }
    }

    Ok(track)
}

/// `name FROM TO`, or `name VALUE` for a value that stays the same.
fn decode_pair<S: knuffel::traits::ErrorSpan>(
    node: &knuffel::ast::SpannedNode<S>,
    ctx: &mut knuffel::decode::Context<S>,
) -> Result<(f64, f64), DecodeError<S>> {
    let mut values = Vec::new();
    for val in node.arguments.iter() {
        let v: FloatOrInt<{ i32::MIN }, { i32::MAX }> =
            knuffel::traits::DecodeScalar::decode(val, ctx)?;
        values.push(v.0);
    }
    for name in node.properties.keys() {
        ctx.emit_error(DecodeError::unexpected(
            name,
            "property",
            format!("unexpected property `{}`", name.escape_default()),
        ));
    }
    match values[..] {
        [v] => Ok((v, v)),
        [a, b] => Ok((a, b)),
        _ => Err(DecodeError::missing(
            node,
            "expected one value, or two (from and to)",
        )),
    }
}

impl<S> knuffel::Decode<S> for HorizontalViewMovementAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for WindowMovementAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for WindowOpenAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().anim;
        let mut custom_shader = None;
        let anim = Animation::decode_node(node, ctx, default, |child, ctx| {
            if &**child.node_name == "custom-shader" {
                custom_shader = parse_arg_node("custom-shader", child, ctx)?;
                Ok(true)
            } else {
                Ok(false)
            }
        })?;

        Ok(Self {
            anim,
            custom_shader,
        })
    }
}

impl<S> knuffel::Decode<S> for WindowCloseAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().anim;
        let mut custom_shader = None;
        let anim = Animation::decode_node(node, ctx, default, |child, ctx| {
            if &**child.node_name == "custom-shader" {
                custom_shader = parse_arg_node("custom-shader", child, ctx)?;
                Ok(true)
            } else {
                Ok(false)
            }
        })?;

        Ok(Self {
            anim,
            custom_shader,
        })
    }
}

impl<S> knuffel::Decode<S> for WindowResizeAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().anim;
        let mut custom_shader = None;
        let anim = Animation::decode_node(node, ctx, default, |child, ctx| {
            if &**child.node_name == "custom-shader" {
                custom_shader = parse_arg_node("custom-shader", child, ctx)?;
                Ok(true)
            } else {
                Ok(false)
            }
        })?;

        Ok(Self {
            anim,
            custom_shader,
        })
    }
}

impl<S> knuffel::Decode<S> for ConfigNotificationOpenCloseAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for ExitConfirmationOpenCloseAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for ScreenshotUiOpenAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for OverviewOpenCloseAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl<S> knuffel::Decode<S> for RecentWindowsCloseAnim
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let default = Self::default().0;
        Ok(Self(Animation::decode_node(node, ctx, default, |_, _| {
            Ok(false)
        })?))
    }
}

impl Animation {
    pub fn new_off() -> Self {
        Self {
            off: true,
            kind: Kind::Easing(EasingParams {
                duration_ms: 0,
                curve: Curve::Linear,
            }),
        }
    }

    fn decode_node<S: knuffel::traits::ErrorSpan>(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
        default: Self,
        mut process_children: impl FnMut(
            &knuffel::ast::SpannedNode<S>,
            &mut knuffel::decode::Context<S>,
        ) -> Result<bool, DecodeError<S>>,
    ) -> Result<Self, DecodeError<S>> {
        #[derive(Default, PartialEq)]
        struct OptionalEasingParams {
            duration_ms: Option<u32>,
            curve: Option<Curve>,
        }

        expect_only_children(node, ctx);

        let mut off = false;
        let mut easing_params = OptionalEasingParams::default();
        let mut spring_params = None;

        for child in node.children() {
            match &**child.node_name {
                "off" => {
                    knuffel::decode::check_flag_node(child, ctx);
                    if off {
                        ctx.emit_error(DecodeError::unexpected(
                            &child.node_name,
                            "node",
                            "duplicate node `off`, single node expected",
                        ));
                    } else {
                        off = true;
                    }
                }
                "spring" => {
                    if easing_params != OptionalEasingParams::default() {
                        ctx.emit_error(DecodeError::unexpected(
                            child,
                            "node",
                            "cannot set both spring and easing parameters at once",
                        ));
                    }
                    if spring_params.is_some() {
                        ctx.emit_error(DecodeError::unexpected(
                            &child.node_name,
                            "node",
                            "duplicate node `spring`, single node expected",
                        ));
                    }

                    spring_params = Some(SpringParams::decode_node(child, ctx)?);
                }
                "duration-ms" => {
                    if spring_params.is_some() {
                        ctx.emit_error(DecodeError::unexpected(
                            child,
                            "node",
                            "cannot set both spring and easing parameters at once",
                        ));
                    }
                    if easing_params.duration_ms.is_some() {
                        ctx.emit_error(DecodeError::unexpected(
                            &child.node_name,
                            "node",
                            "duplicate node `duration-ms`, single node expected",
                        ));
                    }

                    easing_params.duration_ms = Some(parse_arg_node("duration-ms", child, ctx)?);
                }
                "curve" => {
                    if spring_params.is_some() {
                        ctx.emit_error(DecodeError::unexpected(
                            child,
                            "node",
                            "cannot set both spring and easing parameters at once",
                        ));
                    }
                    if easing_params.curve.is_some() {
                        ctx.emit_error(DecodeError::unexpected(
                            &child.node_name,
                            "node",
                            "duplicate node `curve`, single node expected",
                        ));
                    }

                    easing_params.curve = decode_curve(child, ctx)?;
                }
                name_str => {
                    if !process_children(child, ctx)? {
                        ctx.emit_error(DecodeError::unexpected(
                            child,
                            "node",
                            format!("unexpected node `{}`", name_str.escape_default()),
                        ));
                    }
                }
            }
        }

        let kind = if let Some(spring_params) = spring_params {
            // Configured spring.
            Kind::Spring(spring_params)
        } else if easing_params == OptionalEasingParams::default() {
            // Did not configure anything.
            default.kind
        } else {
            // Configured easing.
            let default = if let Kind::Easing(easing) = default.kind {
                easing
            } else {
                // Generic fallback values for when the default animation is spring, but the user
                // configured an easing animation.
                EasingParams {
                    duration_ms: 250,
                    curve: Curve::EaseOutCubic,
                }
            };

            Kind::Easing(EasingParams {
                duration_ms: easing_params.duration_ms.unwrap_or(default.duration_ms),
                curve: easing_params.curve.unwrap_or(default.curve),
            })
        };

        Ok(Self { off, kind })
    }
}

impl<S> knuffel::Decode<S> for SpringParams
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        if let Some(type_name) = &node.type_name {
            ctx.emit_error(DecodeError::unexpected(
                type_name,
                "type name",
                "no type name expected for this node",
            ));
        }
        if let Some(val) = node.arguments.first() {
            ctx.emit_error(DecodeError::unexpected(
                &val.literal,
                "argument",
                "unexpected argument",
            ));
        }
        for child in node.children() {
            ctx.emit_error(DecodeError::unexpected(
                child,
                "node",
                format!("unexpected node `{}`", child.node_name.escape_default()),
            ));
        }

        let mut damping_ratio = None;
        let mut stiffness = None;
        let mut epsilon = None;
        for (name, val) in &node.properties {
            match &***name {
                "damping-ratio" => {
                    damping_ratio = Some(knuffel::traits::DecodeScalar::decode(val, ctx)?);
                }
                "stiffness" => {
                    stiffness = Some(knuffel::traits::DecodeScalar::decode(val, ctx)?);
                }
                "epsilon" => {
                    epsilon = Some(knuffel::traits::DecodeScalar::decode(val, ctx)?);
                }
                name_str => {
                    ctx.emit_error(DecodeError::unexpected(
                        name,
                        "property",
                        format!("unexpected property `{}`", name_str.escape_default()),
                    ));
                }
            }
        }
        let damping_ratio = damping_ratio
            .ok_or_else(|| DecodeError::missing(node, "property `damping-ratio` is required"))?;
        let stiffness = stiffness
            .ok_or_else(|| DecodeError::missing(node, "property `stiffness` is required"))?;
        let epsilon =
            epsilon.ok_or_else(|| DecodeError::missing(node, "property `epsilon` is required"))?;

        if !(0.1..=10.).contains(&damping_ratio) {
            ctx.emit_error(DecodeError::conversion(
                node,
                "damping-ratio must be between 0.1 and 10.0",
            ));
        }
        if stiffness < 1 {
            ctx.emit_error(DecodeError::conversion(node, "stiffness must be >= 1"));
        }
        if !(0.00001..=0.1).contains(&epsilon) {
            ctx.emit_error(DecodeError::conversion(
                node,
                "epsilon must be between 0.00001 and 0.1",
            ));
        }

        Ok(SpringParams {
            damping_ratio,
            stiffness,
            epsilon,
        })
    }
}

fn decode_curve<S: knuffel::traits::ErrorSpan>(
    child: &knuffel::ast::SpannedNode<S>,
    ctx: &mut knuffel::decode::Context<S>,
) -> Result<Option<Curve>, DecodeError<S>> {
    let mut iter_args = child.arguments.iter();
    let val = iter_args.next().ok_or_else(|| {
        DecodeError::missing(child, "additional argument `curve` is required")
    })?;
    let animation_curve_string: String =
        knuffel::traits::DecodeScalar::decode(val, ctx)?;

    let animation_curve = match animation_curve_string.as_str() {
        "linear" => Some(Curve::Linear),
        "ease-out-quad" => Some(Curve::EaseOutQuad),
        "ease-out-cubic" => Some(Curve::EaseOutCubic),
        "ease-out-expo" => Some(Curve::EaseOutExpo),
        "ease-in-quad" => Some(Curve::EaseInQuad),
        "ease-in-cubic" => Some(Curve::EaseInCubic),
        "ease-in-out-cubic" => Some(Curve::EaseInOutCubic),
        "cubic-bezier" => {
            let val = iter_args.next().ok_or_else(|| {
                DecodeError::missing(
                    child,
                    "missing x1 coordinate for cubic Bézier curve control point",
                )
            })?;
            // the X axis represents time frame so it cannot be negative
            // or larger than 1
            let x1: FloatOrInt<0, 1> =
                knuffel::traits::DecodeScalar::decode(val, ctx)?;
            let val = iter_args.next().ok_or_else(|| {
                DecodeError::missing(
                    child,
                    "missing y1 coordinate for cubic Bézier curve control point",
                )
            })?;
            let y1: FloatOrInt<{ i32::MIN }, { i32::MAX }> =
                knuffel::traits::DecodeScalar::decode(val, ctx)?;
            let val = iter_args.next().ok_or_else(|| {
                DecodeError::missing(
                    child,
                    "missing x2 coordinate for cubic Bézier curve control point",
                )
            })?;
            let x2: FloatOrInt<0, 1> =
                knuffel::traits::DecodeScalar::decode(val, ctx)?;
            let val = iter_args.next().ok_or_else(|| {
                DecodeError::missing(
                    child,
                    "missing y2 coordinate for cubic Bézier curve control point",
                )
            })?;
            let y2: FloatOrInt<{ i32::MIN }, { i32::MAX }> =
                knuffel::traits::DecodeScalar::decode(val, ctx)?;

            Some(Curve::CubicBezier(x1.0, y1.0, x2.0, y2.0))
        }
        unexpected_curve => {
            ctx.emit_error(DecodeError::unexpected(
                &val.literal,
                "argument",
                format!(
                    "unexpected animation curve `{unexpected_curve}`. \
                    Supported curves: `linear`, `ease-out-quad`, `ease-out-cubic`, \
                    `ease-out-expo`, `ease-in-quad`, `ease-in-cubic`, `ease-in-out-cubic` \
                    and `cubic-bezier`."
                ),
            ));

            None
        }
    };

    if let Some(val) = iter_args.next() {
        ctx.emit_error(DecodeError::unexpected(
            &val.literal,
            "argument",
            "unexpected argument",
        ));
    }
    for name in child.properties.keys() {
        ctx.emit_error(DecodeError::unexpected(
            name,
            "property",
            format!("unexpected property `{}`", name.escape_default()),
        ));
    }
    for child in child.children() {
        ctx.emit_error(DecodeError::unexpected(
            child,
            "node",
            format!("unexpected node `{}`", child.node_name.escape_default()),
        ));
    }


    Ok(animation_curve)
}
