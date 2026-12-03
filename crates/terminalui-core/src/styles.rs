//! Shared typed styles and interaction states for nodes.
use serde::{Deserialize, Serialize};

/// A color token or explicit hexadecimal color. The only textual style value is a color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleColor {
    Theme(ThemeColor),
    Rgb { red: u8, green: u8, blue: u8 },
    Indexed(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeColor {
    Background,
    Foreground,
    Primary,
    Secondary,
    Muted,
    Accent,
    Destructive,
    Success,
    Warning,
    Border,
    Ring,
}

impl From<ThemeColor> for StyleColor {
    fn from(color: ThemeColor) -> Self {
        Self::Theme(color)
    }
}

impl StyleColor {
    pub fn resolve(&self, theme: &crate::Theme) -> ratatui::style::Color {
        use ratatui::style::Color;
        match self {
            Self::Rgb { red, green, blue } => Color::Rgb(*red, *green, *blue),
            Self::Indexed(index) => Color::Indexed(*index),
            Self::Theme(role) => match role {
                ThemeColor::Background => theme.background,
                ThemeColor::Foreground => theme.foreground,
                ThemeColor::Primary => theme.primary,
                ThemeColor::Secondary => theme.secondary,
                ThemeColor::Muted => theme.muted,
                ThemeColor::Accent => theme.accent,
                ThemeColor::Destructive => theme.destructive,
                ThemeColor::Success => theme.success,
                ThemeColor::Warning => theme.warning,
                ThemeColor::Border => theme.border,
                ThemeColor::Ring => theme.ring,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionState {
    Disabled,
    Loading,
    Pressed,
    Active,
    Selected,
    Hovered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderKind {
    None,
    Plain,
    Rounded,
    Double,
    Thick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerRadius {
    None,
    Small,
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleGlyph {
    Space,
    Dot,
    Bullet,
    Bar,
    VerticalBar,
    Slash,
    Backslash,
    Arrow,
    Chevron,
    Check,
    Cross,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    Compact,
    Full,
    Rounded,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Always,
    Never,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    Block,
    Underline,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorMode {
    Steady,
    Blinking,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleRenderStyle {
    Native,
    Halftone,
    Braille,
    Ascii,
    DenseAscii,
    Numbers,
    Binary,
    Letters,
    Blocks,
    Squares,
    Lines,
    Dither,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleEasing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

/// The property kinds components may consume from the shared style list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Foreground(StyleColor),
    Background(StyleColor),
    Color(StyleColor),
    Accent(StyleColor),
    Muted(StyleColor),
    Border {
        color: Option<StyleColor>,
        kind: BorderKind,
        radius: CornerRadius,
    },
    Radius(CornerRadius),
    Padding {
        horizontal: i64,
        vertical: i64,
    },
    Gap(i64),
    Width(i64),
    Height(i64),
    Bold(bool),
    BoldCurrent(bool),
    BoldSelected(bool),
    SelectedForeground(StyleColor),
    SelectedBackground(StyleColor),
    HighlightForeground(StyleColor),
    HighlightBackground(StyleColor),
    FocusRing(StyleColor),
    DisabledForeground(StyleColor),
    Fill(StyleColor),
    Track(StyleColor),
    Thumb(StyleColor),
    Line(StyleColor),
    Grid(StyleColor),
    Label(StyleColor),
    Latest(StyleColor),
    Axis(StyleColor),
    Band(StyleColor),
    Median(StyleColor),
    Whisker(StyleColor),
    Outlier(StyleColor),
    Positive(StyleColor),
    Negative(StyleColor),
    Neutral(StyleColor),
    On(StyleColor),
    Off(StyleColor),
    Pending(StyleColor),
    Done(StyleColor),
    Failed(StyleColor),
    Warning(StyleColor),
    SeparatorColor(StyleColor),
    Placeholder(StyleColor),
    Command(StyleColor),
    Output(StyleColor),
    Icon(StyleColor),
    Shortcut(StyleColor),
    Chevron(StyleColor),
    Indicator(StyleColor),
    Marker(StyleColor),
    Connector(StyleColor),
    Bar(StyleColor),
    Checked(StyleColor),
    ActiveColor(StyleColor),
    DisabledFill(StyleColor),
    OpenBackground(StyleColor),
    Header(StyleColor),
    Live(StyleColor),
    Up(StyleColor),
    Down(StyleColor),
    Value(StyleColor),
    Warn(StyleColor),
    TrackColor(StyleColor),
    ThumbColor(StyleColor),
    Divider(StyleColor),
    PendingColor(StyleColor),
    Scrollbar(Styles),
    Presentation(Presentation),
    RenderPresentation(StyleRenderStyle),
    ScrollbarVisibility(Visibility),
    MaxVisible(i64),
    IntervalMilliseconds(i64),
    BlinkMilliseconds(i64),
    Opacity(f64),
    WarningThreshold(f64),
    WidthPercent(i64),
    CompactWidth(i64),
    FieldGap(i64),
    PaddingX(i64),
    Glyph(StyleGlyph),
    Separator(StyleGlyph),
    CheckedGlyph(StyleGlyph),
    UncheckedGlyph(StyleGlyph),
    RowGlyph(StyleGlyph),
    ColumnGlyph(StyleGlyph),
    Visibility(Visibility),
    CursorShape(CursorShape),
    CursorMode(CursorMode),
    Cursor {
        shape: CursorShape,
        mode: CursorMode,
        blink_ms: i64,
    },
    Easing(StyleEasing),
    Disabled(Styles),
    Loading(Styles),
    Pressed(Styles),
    Active(Styles),
    Selected(Styles),
    Hovered(Styles),
}

/// A single list of styles shared by every node and component.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Styles(pub Vec<Style>);

impl Styles {
    pub fn push(&mut self, style: Style) {
        self.0.push(style);
    }
    pub fn set(&mut self, style: Style) {
        let kind = style.kind();
        if let Some(index) = self.0.iter().position(|current| current.kind() == kind) {
            self.0[index] = style;
            let mut seen = false;
            self.0.retain(|current| {
                if current.kind() != kind {
                    return true;
                }
                if !seen {
                    seen = true;
                    true
                } else {
                    false
                }
            });
        } else {
            self.push(style);
        }
    }
    pub fn remove(&mut self, kind: crate::style_kind::StyleKind) -> usize {
        let before = self.0.len();
        self.0.retain(|style| style.kind() != kind);
        before - self.0.len()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn extend(&mut self, styles: impl IntoIterator<Item = Style>) {
        self.0.extend(styles);
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn resolve(&self, states: &[InteractionState]) -> Vec<&Style> {
        fn collect<'a>(styles: &'a Styles, states: &[InteractionState], out: &mut Vec<&'a Style>) {
            for style in &styles.0 {
                let nested = match style {
                    Style::Disabled(styles) if states.contains(&InteractionState::Disabled) => {
                        Some(styles)
                    }
                    Style::Loading(styles) if states.contains(&InteractionState::Loading) => {
                        Some(styles)
                    }
                    Style::Pressed(styles) if states.contains(&InteractionState::Pressed) => {
                        Some(styles)
                    }
                    Style::Active(styles) if states.contains(&InteractionState::Active) => {
                        Some(styles)
                    }
                    Style::Selected(styles) if states.contains(&InteractionState::Selected) => {
                        Some(styles)
                    }
                    Style::Hovered(styles) if states.contains(&InteractionState::Hovered) => {
                        Some(styles)
                    }
                    Style::Disabled(_)
                    | Style::Loading(_)
                    | Style::Pressed(_)
                    | Style::Active(_)
                    | Style::Selected(_)
                    | Style::Hovered(_) => None,
                    _ => {
                        out.push(style);
                        None
                    }
                };
                if let Some(nested) = nested {
                    collect(nested, states, out);
                }
            }
        }
        let mut out = Vec::new();
        collect(self, states, &mut out);
        out
    }
}
