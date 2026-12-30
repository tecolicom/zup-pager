//! What a span of the source is: the labels of the colors of md.pm.

macro_rules! roles {
    ($($name:ident => $label:literal,)*) => {
        /// The role of a span of the source.  The label of each is that of
        /// the colormap of md.pm (App-mdee 2.00, md.pm 824-833), except
        /// `escape`, which is the backslash of an escape, and `link_url`, the
        /// `(URL)` of an inline link.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Role {
            $($name,)*
        }

        impl Role {
            /// Every role, in the order of the labels of md.pm.
            pub const ALL: &[Role] = &[$(Role::$name,)*];

            /// The label of the colormap.
            pub fn label(self) -> &'static str {
                match self {
                    $(Role::$name => $label,)*
                }
            }

            /// The role of a label of the colormap.
            pub fn from_label(label: &str) -> Option<Role> {
                match label {
                    $($label => Some(Role::$name),)*
                    _ => None,
                }
            }
        }
    };
}

roles! {
    CodeMark => "code_mark",
    CodeTick => "code_tick",
    CodeInfo => "code_info",
    CodeBlock => "code_block",
    CodeInline => "code_inline",
    MetaMark => "meta_mark",
    MetaBlock => "meta_block",
    Comment => "comment",
    Link => "link",
    Image => "image",
    ImageLink => "image_link",
    H1 => "h1",
    H2 => "h2",
    H3 => "h3",
    H4 => "h4",
    H5 => "h5",
    H6 => "h6",
    Bold => "bold",
    Italic => "italic",
    Strike => "strike",
    EmphasisMark => "emphasis_mark",
    BoldMark => "bold_mark",
    ItalicMark => "italic_mark",
    StrikeMark => "strike_mark",
    LinkMark => "link_mark",
    BrMark => "br_mark",
    DefinitionMark => "definition_mark",
    Blockquote => "blockquote",
    HorizontalRule => "horizontal_rule",
    Escape => "escape",
    LinkUrl => "link_url",
}

impl Role {
    /// The heading of a level, 1 to 6.
    pub fn heading(level: u8) -> Option<Role> {
        [Role::H1, Role::H2, Role::H3, Role::H4, Role::H5, Role::H6]
            .get(usize::from(level).checked_sub(1)?)
            .copied()
    }

    /// A mark, which level 2 hides when its color is `hide`.
    pub fn is_mark(self) -> bool {
        matches!(
            self,
            Role::CodeTick
                | Role::EmphasisMark
                | Role::BoldMark
                | Role::ItalicMark
                | Role::StrikeMark
                | Role::LinkMark
                | Role::LinkUrl
                | Role::BrMark
        )
    }
}
