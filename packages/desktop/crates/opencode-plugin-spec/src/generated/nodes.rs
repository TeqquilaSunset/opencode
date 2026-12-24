//! The `ui.*` node vocabulary and each node's props, for decoding props tables by key.
//! Generated from crates/opencode-plugin-spec/contract.json by `cargo run -p opencode-plugin-spec -- --write`. Do not edit.

use crate::props::PackedProps;
use crate::{PropsSpec, string_enum};

string_enum! {
    /// A `ui.*` node constructor.
    pub enum NodeKind {
        /// A container with no direction of its own: children stack on top of each other.
        Box = "box",
        /// A horizontal stack.
        Row = "row",
        /// A vertical stack.
        Col = "col",
        /// A layout container whose border takes room in layout, snapped to device pixels at every display scale as a CSS `border-box` border does.
        Frame = "frame",
        /// Flexible space in a stack.
        Spacer = "spacer",
        /// A 1 px rule, laid out as a 1px CSS border is: one device pixel up to 1.5x, two at 2x. A box whose height counts its border holds it beside its content.
        Divider = "divider",
        /// Text. Values after the props fill `{1}`, `{2}`... in `content`, written straight into the text: `ui.text("{1} / {2}", VALUE, read, write)`. Other braces stay as they are.
        Text = "text",
        /// Inline rich text with styled spans, strikethroughs, and links (`onLink`).
        Rich = "rich",
        /// One of the app's icons.
        Icon = "icon",
        /// An image the host holds, or loads from `src`. While it loads its box shows the `placeholder`; `fallback` takes its place when it fails (a site's letter in place of its icon).
        Image = "image",
        /// A native video player bound to a `Video` handle or `src` (HTTP/HTTPS URL, server path, plugin file, or workspace file), with optional playback props, poster image, and native controls.
        Video = "video",
        /// Wraps children with a custom WGSL fragment shader (desktop, requires `shaders`) and/or a `ColorMatrix` filter (desktop and `wasm32`).
        Shader = "shader",
        /// A native GPU 2D vector canvas rendering declarative shapes (lines, polylines, polygons, rounded rects, circles/arcs, and SVG paths) with optional child overlay nodes and pointer/scroll callbacks.
        Canvas = "canvas",
        /// An interactive GPU framebuffer/media surface rendering an `Images` handle (including live `Images.UpdateRgba` streams) with normalized pointer, scroll, and keyboard input callbacks.
        Surface = "surface",
        /// A number shown as text. Hosts that can animate changed digits do.
        Metric = "metric",
        /// Text with the app's loading shimmer.
        Shimmer = "shimmer",
        /// A keyboard shortcut chip.
        Keybind = "keybind",
        /// The app's own button.
        Button = "button",
        /// The app's own icon button.
        IconButton = "iconButton",
        /// The app's own switch.
        Switch = "switch",
        /// Desktop's compact checkbox with its label.
        Checkbox = "checkbox",
        /// A radio row.
        Radio = "radio",
        /// The app's own text field.
        Field = "field",
        /// A listbox container (`role="listbox"`) of selectable `ui.option` rows.
        Listbox = "listbox",
        /// One selectable option row (`role="option"`) inside a `ui.listbox`.
        Option = "option",
        /// Desktop's select dropdown control.
        Select = "select",
        /// The app's segmented control.
        Segmented = "segmented",
        /// The app's spinner.
        Loader = "loader",
        /// The app's progress ring: a track and an arc from twelve o'clock, clockwise.
        ProgressCircle = "progressCircle",
        /// A themed linear progress track with optional 30 fps indeterminate sweep.
        ProgressBar = "progressBar",
        /// A pill or underline tab bar with labels, optional icons, and badges.
        Tabs = "tabs",
        /// An expandable disclosure section wrapping `rune_kit::Collapsible`.
        Collapsible = "collapsible",
        /// A range slider wrapping `rune_kit::Slider` with optional numeric readout.
        Slider = "slider",
        /// A structured data table with optional sticky header, sorting, and row selection.
        Table = "table",
        /// A controlled hierarchical tree view for custom outlines and structured items.
        Tree = "tree",
        /// A line, bar, or compact sparkline chart backed by `rune-kit`.
        Chart = "chart",
        /// A server's health indicator, for a server source's row.
        ServerIndicator = "serverIndicator",
        /// A status capsule.
        Pill = "pill",
        /// Desktop's compact badge.
        Badge = "badge",
        /// A settings row: title and description beside a control.
        SettingsRow = "settingsRow",
        /// A card of settings rows.
        SettingsList = "settingsList",
        /// A popover row that opens a nested popover.
        FlyoutRow = "flyoutRow",
        /// The app's dialog header: title, description and close button. Its close button closes this plugin's dialog, as Esc does.
        DialogHeader = "dialogHeader",
        /// Wraps `children[0]` (trigger) and shows rich `UiNode` `children[1]` in a floating tooltip surface while hovered or while `open` is true.
        Tooltip = "tooltip",
        /// Wraps children as a draggable item matched to `ui.dropZone` targets in the same `group`.
        DragItem = "dragItem",
        /// Drop target accepting items from `ui.dragItem` sources in the same `group`, with before/inside/after placement.
        DropZone = "dropZone",
        /// Two panes separated by a pointer- and keyboard-resizable divider.
        SplitPane = "splitPane",
        /// An inline syntax-highlighted code snippet without requiring a workspace file.
        Code = "code",
        /// Markdown, as the timeline draws a reply.
        Markdown = "markdown",
        /// A long list that builds only its visible rows.
        VirtualList = "virtualList",
        /// A terminal.
        TerminalSurface = "terminalSurface",
        /// A terminal tab's label: its prompt glyph and title, at most 160 wide.
        TerminalTabLabel = "terminalTabLabel",
        /// A highlighted file.
        CodeView = "codeView",
        /// Changes, split or unified.
        DiffView = "diffView",
        /// A folder's file tree.
        FileTree = "fileTree",
        /// A resizable sidebar at a panel's start or end, its children stacked in it.
        PanelSidebar = "panelSidebar",
        /// The app's Open in split button for a path.
        OpenInButton = "openInButton",
        /// An interactive UI outline, from a ```` ```ui ```` code block.
        GenUi = "genUi",
    }
}

string_enum! {
    /// What a node is for.
    pub enum NodeCategory {
        /// `layout` nodes.
        Layout = "layout",
        /// `content` nodes.
        Content = "content",
        /// `control` nodes.
        Control = "control",
        /// `native` nodes.
        Native = "native",
    }
}

impl NodeKind {
    pub fn category(self) -> NodeCategory {
        match self {
            Self::Box | Self::Row | Self::Col | Self::Frame | Self::Spacer | Self::Divider | Self::Listbox | Self::Option | Self::SplitPane => NodeCategory::Layout,
            Self::Text | Self::Rich | Self::Icon | Self::Image | Self::Video | Self::Shader | Self::Canvas | Self::Surface | Self::Metric | Self::Shimmer | Self::Keybind | Self::ProgressCircle | Self::ProgressBar | Self::Table | Self::Tree | Self::Chart => NodeCategory::Content,
            Self::Button | Self::IconButton | Self::Switch | Self::Checkbox | Self::Radio | Self::Field | Self::Select | Self::Segmented | Self::Loader | Self::Tabs | Self::Collapsible | Self::Slider | Self::ServerIndicator | Self::Pill | Self::Badge | Self::SettingsRow | Self::SettingsList | Self::FlyoutRow | Self::DialogHeader | Self::Tooltip | Self::DragItem | Self::DropZone => NodeCategory::Control,
            Self::Code | Self::Markdown | Self::VirtualList | Self::TerminalSurface | Self::TerminalTabLabel | Self::CodeView | Self::DiffView | Self::FileTree | Self::PanelSidebar | Self::OpenInButton | Self::GenUi => NodeCategory::Native,
        }
    }

    /// The host renders it with a native engine.
    pub fn is_native(self) -> bool {
        self.category() == NodeCategory::Native
    }

    /// Its props, by key.
    pub fn props(self) -> &'static PropsSpec {
        match self {
            Self::Box | Self::Row | Self::Col => &UI_BOX_PROPS,
            Self::Frame => &UI_FRAME_PROPS,
            Self::Spacer => &UI_SPACER_PROPS,
            Self::Divider => &UI_DIVIDER_PROPS,
            Self::Text | Self::Rich | Self::Shimmer => &UI_TEXT_PROPS,
            Self::Icon => &UI_ICON_PROPS,
            Self::Image => &UI_IMAGE_PROPS,
            Self::Video => &UI_VIDEO_PROPS,
            Self::Shader => &UI_SHADER_PROPS,
            Self::Canvas => &UI_CANVAS_PROPS,
            Self::Surface => &UI_SURFACE_PROPS,
            Self::Metric => &UI_METRIC_PROPS,
            Self::Keybind => &UI_KEYBIND_PROPS,
            Self::Button => &UI_BUTTON_PROPS,
            Self::IconButton => &UI_ICON_BUTTON_PROPS,
            Self::Switch => &UI_SWITCH_PROPS,
            Self::Checkbox => &UI_CHECKBOX_PROPS,
            Self::Radio => &UI_RADIO_PROPS,
            Self::Field => &UI_FIELD_PROPS,
            Self::Listbox => &UI_LISTBOX_PROPS,
            Self::Option => &UI_OPTION_PROPS,
            Self::Select => &UI_SELECT_PROPS,
            Self::Segmented => &UI_SEGMENTED_PROPS,
            Self::Loader => &UI_LOADER_PROPS,
            Self::ProgressCircle => &UI_PROGRESS_CIRCLE_PROPS,
            Self::ProgressBar => &UI_PROGRESS_BAR_PROPS,
            Self::Tabs => &UI_TABS_PROPS,
            Self::Collapsible => &UI_COLLAPSIBLE_PROPS,
            Self::Slider => &UI_SLIDER_PROPS,
            Self::Table => &UI_TABLE_PROPS,
            Self::Tree => &UI_TREE_PROPS,
            Self::Chart => &UI_CHART_PROPS,
            Self::ServerIndicator => &UI_SERVER_INDICATOR_PROPS,
            Self::Pill => &UI_PILL_PROPS,
            Self::Badge => &UI_BADGE_PROPS,
            Self::SettingsRow => &UI_SETTINGS_ROW_PROPS,
            Self::SettingsList => &UI_SETTINGS_LIST_PROPS,
            Self::FlyoutRow => &UI_FLYOUT_ROW_PROPS,
            Self::DialogHeader => &UI_DIALOG_HEADER_PROPS,
            Self::Tooltip => &UI_TOOLTIP_PROPS,
            Self::DragItem => &UI_DRAG_ITEM_PROPS,
            Self::DropZone => &UI_DROP_ZONE_PROPS,
            Self::SplitPane => &UI_SPLIT_PANE_PROPS,
            Self::Code => &UI_CODE_PROPS,
            Self::Markdown => &UI_MARKDOWN_PROPS,
            Self::VirtualList => &UI_VIRTUAL_LIST_PROPS,
            Self::TerminalSurface => &UI_TERMINAL_SURFACE_PROPS,
            Self::TerminalTabLabel => &UI_TERMINAL_TAB_LABEL_PROPS,
            Self::CodeView => &UI_CODE_VIEW_PROPS,
            Self::DiffView => &UI_DIFF_VIEW_PROPS,
            Self::FileTree => &UI_FILE_TREE_PROPS,
            Self::PanelSidebar => &UI_PANEL_SIDEBAR_PROPS,
            Self::OpenInButton => &UI_OPEN_IN_BUTTON_PROPS,
            Self::GenUi => &UI_GEN_UI_PROPS,
        }
    }
}

static PACKED_PROPS: PackedProps = PackedProps {
    pool: "UiBadgePropstextvarianticonmonostandardhighContrastUiBoxPropsgapalignUiAlignjustifyUiJustifycenterwrapcolsaspectfillgradientColorangleradialcxcyhoverpressselectedborderborderWidthoutlineoutlineWidthradiuscornersnumbershadowElevationraiseclipscrollYscrollXstickBottomdragAxisfocusabledisabledonPressmenuTriggeronMiddlePressonHoveronScrollonDragonLinkhoverTransitionhoverGrouphoverGroupColorrevealOnHoverscalerotateoriginUiPointoffsetpressScalepressOffsetbounceloopenterexitlayoutmatchedmatchedCropcolorUiButtonPropsButtonVariantsizeControlSizeloadingpressedautofocusfocusReturnUiCanvasPropsviewBoxshapesCanvasOpcrisponPointerDownonPointerMoveonPointerUpUiChartPropskindlabelsstringseriesUiChartSeriesrangehorizontalhoveredIndexheightUiCheckboxPropsdescriptioncheckedindeterminatesurfacepresentationonChangeUiCodePropscontentlanguagelineNumbersmaxLinesUiCodeViewPropsdocCodeDocumentlineWrapshowLineNumbersrevealLineUiCollapsiblePropstitleopenbadgearrowghostonToggleUiDialogHeaderPropshideClosecloseLabelwrapTitleUiDiffViewPropsdiffDiffDocumentmodeDiffModeexpandfilelistUiDividerPropsverticalUiDragItemPropsgroupdatalabelonDragStartonDragEndUiDropZonePropsonDragOveronDropUiFieldPropseditorEditorplaceholderinvalidsecurereadOnlymultilineFieldVariantclearablefocusDownkeysonSubmitonPasteUiFileTreePropstreeFileTreeModelallowedkindsfilterselectedPathhighlightedPathonSelectonContextMenunarrowwidthUiFlyoutRowPropsdetailpopoverpropsalertsideSideUiFramePropsdirectionUiDirectionborderSidesfocusGrouponKeystickyToponFileDropUiGenUiPropssourcestreamingUiIconButtonPropsexpandedkeybindUiIconPropstoneTonespinessentialUiImagePropsimageImageIdsrcfitImageFitfadeInpreviewUiKeybindPropscommandUiLayoutPropskeywhminWminHmaxWmaxHgrowshrinkpadpxpyptprpbplmmxmymtmrmbmlpinUiPinopacityroleRolehelphelpSidehelpOpendircursorUiListboxPropsUiLoaderPropsUiMarkdownPropslineHeighthighlightsstring | MarkdownHighlightselectableUiMetricPropsvaluetabularanimateweightFontWeighttrackingUiOpenInButtonPropspathUiOptionPropsUiPanelSidebarPropsidminWidthmaxWidthlockedUiPillPropsUiProgressBarPropsmaxUiProgressCirclePropspercentageappearanceProgressAppearancestrokeWidthtrackoverlayprogressUiRadioPropsUiSegmentedPropsitemsUiSegmentedItemshowLabelsUiSelectPropsoptionsUiSelectOptionUiServerIndicatorPropshealthServerHealthauthconnectingUiSettingsListPropscatalogUiSettingsRowPropsUiShaderPropsshaderuniformsuniformIdtextures(ImageId | string | ShaderTextureRef)clockpendingShaderPendingColorFilterSpecUiSliderPropsminstepshowValueUiSpacerPropsUiSplitPanePropsSplitDirectionminSizemaxSizeonResizeUiSurfacePropsonKeyDownonKeyUpcaptureKeysUiSwitchPropsUiTablePropscolumnsUiTableColumnrows{ [string]: any }rowKeysortKeysortDirselectedKeystickyHeaderstripedcompactonSortonRowPressUiTabsPropsUiTabItemUiTerminalSurfacePropssessionPtySessionfontFamilyfontSizefocusedsessionIdUiTerminalTabLabelPropsUiTextPropsnoWraptruncatefadeOuttextAlignAlignUiTooltipPropsUiTreePropsTreeNodeSpecselectedIdexpandedIdsindentUiVideoPropsvideoVideoIdplayingmutedvolumecontrolsposterUiVirtualListPropscountestimatedRowHeightversionrowVersionsMemoVersionrenderRowonVisibleRowsscrollToIndex",
    prop_name_off: &[
        12, 16, 23, 27, 31, 39, 61, 64, 76, 92, 98, 102, 106, 112, 116, 129, 134, 140, 142, 144,
        149, 154, 162, 168, 179, 186, 198, 204, 217, 232, 237, 241, 248, 255, 266, 274, 283, 291, 298, 309,
        322, 329, 337, 343, 349, 364, 374, 389, 402, 407, 413, 426, 432, 442, 453, 459, 463, 468, 472, 478,
        485, 496, 12, 23, 16, 527, 283, 542, 549, 291, 298, 556, 565, 589, 596, 610, 615, 628, 641, 329,
        664, 668, 680, 699, 704, 714, 726, 322, 12, 747, 758, 765, 778, 785, 283, 797, 816, 823, 98, 831,
        842, 865, 880, 888, 903, 931, 936, 23, 940, 945, 950, 527, 955, 931, 747, 940, 982, 991, 1001, 1025,
        1041, 1053, 1059, 903, 1063, 1081, 496, 1104, 1109, 1113, 283, 1118, 1129, 1104, 283, 1153, 1163, 1181, 1193, 527,
        1204, 1211, 283, 1217, 1225, 27, 831, 16, 23, 1246, 1255, 1264, 1268, 1276, 1298, 1315, 1322, 1327, 1333, 1345,
        1360, 1368, 1381, 1387, 12, 23, 1408, 1414, 1421, 1426, 1431, 198, 1451, 1471, 565, 1482, 1264, 1492, 1368, 1497,
        1506, 1528, 1534, 23, 16, 527, 283, 549, 1560, 496, 1568, 291, 298, 556, 565, 527, 496, 1586, 374, 389,
        1594, 1598, 1619, 1631, 1634, 198, 1193, 1645, 1651, 1672, 1264, 1692, 1695, 1696, 1697, 1701, 1705, 1709, 1713, 1717,
        1723, 1726, 1728, 1730, 1732, 1734, 1736, 1738, 1739, 1741, 1743, 1745, 1747, 1749, 1751, 1759, 1766, 1113, 1774, 1778,
        1786, 1794, 1797, 527, 1528, 527, 1845, 1855, 1891, 1534, 343, 1914, 12, 1919, 1926, 527, 1933, 1845, 1949, 496,
        1976, 154, 2012, 1387, 2014, 2022, 2030, 12, 23, 1586, 549, 291, 1914, 2065, 1586, 726, 765, 1113, 2089, 2099,
        527, 2127, 2138, 2143, 2150, 12, 747, 758, 1586, 1845, 283, 797, 2186, 1914, 797, 2206, 1914, 1193, 2229, 283,
        797, 2272, 2290, 2294, 931, 2323, 2012, 931, 747, 2361, 2367, 2375, 2384, 2429, 2434, 1327, 1914, 2482, 2065, 2485,
        1113, 2489, 283, 527, 797, 1794, 527, 2541, 2548, 2555, 1619, 1631, 1634, 198, 1193, 274, 615, 628, 641, 329,
        2577, 2586, 2593, 758, 283, 797, 2629, 2649, 2670, 2676, 2683, 2690, 2701, 2713, 2720, 2727, 2733, 2186, 1914, 16,
        527, 797, 2785, 2802, 2812, 2820, 1387, 726, 1381, 2827, 2785, 931, 154, 527, 1933, 1845, 1949, 496, 27, 1919,
        98, 2870, 2876, 2884, 1891, 2891, 842, 343, 374, 389, 1431, 64, 61, 936, 283, 2186, 2942, 2952, 2963, 1360,
        955, 2981, 1631, 2993, 3000, 459, 3005, 1634, 198, 3011, 3019, 3043, 3048, 3066, 3073, 241, 3095, 2670, 61, 3104,
        329, 3117,
    ],
    prop_name_len: &[
        4, 7, 4, 4, 8, 12, 3, 5, 7, 6, 4, 4, 6, 4, 8, 5, 6, 2, 2, 5,
        5, 8, 6, 11, 7, 12, 6, 7, 6, 5, 4, 7, 7, 11, 8, 9, 8, 7, 11, 13,
        7, 8, 6, 6, 15, 10, 15, 13, 5, 6, 6, 6, 10, 11, 6, 4, 5, 4, 6, 7,
        11, 5, 4, 4, 7, 4, 8, 7, 7, 7, 11, 9, 11, 7, 6, 5, 13, 13, 11, 8,
        4, 6, 6, 5, 10, 12, 6, 7, 4, 11, 7, 13, 7, 12, 8, 8, 7, 8, 4, 11,
        8, 3, 8, 15, 10, 5, 4, 4, 5, 5, 5, 4, 8, 5, 11, 5, 9, 10, 9, 4,
        4, 6, 4, 10, 4, 8, 5, 5, 4, 5, 8, 11, 9, 5, 8, 10, 6, 6, 11, 4,
        7, 6, 8, 8, 9, 4, 11, 7, 4, 9, 9, 4, 8, 7, 4, 7, 5, 6, 12, 15,
        8, 13, 6, 5, 4, 4, 6, 7, 5, 5, 4, 6, 9, 11, 11, 10, 4, 5, 13, 9,
        10, 6, 9, 4, 7, 4, 8, 7, 8, 5, 7, 7, 11, 9, 11, 4, 5, 4, 15, 13,
        4, 9, 5, 3, 3, 6, 11, 6, 7, 7, 4, 3, 1, 1, 4, 4, 4, 4, 4, 6,
        3, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 3, 7, 4, 5, 4, 8,
        8, 3, 6, 4, 6, 4, 10, 10, 10, 9, 6, 5, 4, 7, 7, 4, 6, 10, 8, 5,
        4, 8, 2, 5, 8, 8, 6, 4, 4, 4, 7, 7, 5, 3, 4, 6, 13, 5, 10, 10,
        4, 11, 5, 7, 8, 4, 11, 7, 4, 10, 8, 8, 5, 5, 8, 10, 5, 11, 7, 8,
        8, 6, 4, 10, 5, 7, 2, 5, 11, 6, 8, 9, 8, 5, 7, 6, 5, 3, 3, 4,
        5, 9, 8, 4, 8, 3, 4, 7, 7, 8, 5, 3, 3, 6, 11, 9, 13, 13, 11, 8,
        9, 7, 11, 7, 8, 8, 7, 4, 6, 7, 7, 11, 12, 7, 7, 6, 10, 5, 5, 7,
        4, 8, 7, 10, 8, 7, 5, 6, 6, 9, 7, 5, 8, 4, 6, 10, 8, 5, 4, 7,
        4, 6, 8, 7, 10, 9, 8, 6, 15, 13, 4, 5, 3, 4, 8, 5, 10, 11, 6, 8,
        8, 5, 3, 7, 5, 4, 6, 3, 6, 8, 6, 5, 18, 7, 11, 7, 9, 6, 3, 13,
        8, 13,
    ],
    prop_tag_req: &[
        130, 16, 2, 3, 3, 3, 0, 7, 7, 3, 3, 1, 0, 4, 14, 0, 0, 0, 0, 4,
        4, 3, 4, 0, 4, 0, 0, 14, 7, 3, 16, 3, 3, 3, 16, 3, 3, 8, 3, 8,
        8, 8, 8, 8, 16, 3, 4, 3, 0, 0, 13, 13, 0, 13, 16, 2, 2, 2, 3, 2,
        3, 4, 2, 2, 7, 7, 3, 3, 3, 8, 3, 3, 2, 14, 14, 3, 8, 8, 8, 8,
        144, 14, 142, 14, 3, 1, 0, 8, 130, 2, 131, 3, 16, 3, 3, 8, 130, 2, 3, 3,
        1, 140, 3, 3, 1, 130, 131, 2, 2, 16, 3, 16, 8, 130, 2, 2, 3, 2, 3, 140,
        135, 3, 2, 1, 3, 3, 4, 130, 130, 2, 3, 8, 8, 130, 3, 8, 8, 140, 2, 7,
        3, 3, 3, 3, 3, 3, 3, 7, 2, 3, 2, 14, 8, 8, 140, 14, 15, 2, 2, 2,
        8, 8, 3, 0, 130, 2, 2, 130, 15, 3, 7, 0, 7, 14, 2, 3, 14, 8, 8, 0,
        8, 130, 3, 130, 7, 7, 3, 3, 3, 4, 2, 8, 3, 3, 2, 0, 4, 7, 4, 3,
        3, 3, 12, 2, 7, 0, 4, 3, 3, 2, 2, 2, 5, 5, 0, 0, 0, 0, 0, 3,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 13, 0, 7, 2, 2, 7,
        3, 16, 16, 0, 130, 16, 0, 14, 3, 3, 8, 128, 130, 3, 3, 0, 7, 0, 0, 4,
        130, 3, 130, 0, 0, 0, 3, 130, 2, 7, 3, 8, 0, 0, 16, 0, 3, 2, 128, 7,
        0, 0, 4, 4, 4, 130, 2, 131, 7, 0, 3, 8, 142, 130, 8, 3, 2, 2, 142, 3,
        8, 13, 3, 3, 2, 3, 130, 130, 2, 2, 14, 2, 14, 3, 7, 13, 128, 0, 0, 0,
        2, 3, 3, 16, 8, 7, 0, 0, 0, 8, 12, 2, 7, 0, 4, 3, 16, 16, 16, 16,
        16, 16, 3, 131, 3, 8, 142, 142, 2, 2, 16, 2, 3, 3, 3, 8, 8, 142, 130, 16,
        16, 8, 12, 2, 0, 3, 0, 0, 3, 2, 140, 130, 3, 0, 7, 0, 0, 4, 3, 3,
        3, 3, 3, 3, 3, 7, 1, 8, 4, 3, 7, 7, 0, 3, 3, 142, 2, 14, 0, 8,
        8, 12, 2, 3, 3, 3, 0, 7, 0, 3, 2, 129, 128, 134, 14, 3, 137, 9, 0, 8,
        8, 1,
    ],
    prop_ty_idx: &[
        255, 255, 255, 255, 255, 255, 255, 0, 1, 255, 255, 255, 255, 255, 2, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 3, 4, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 5, 5, 255, 5, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 6, 7, 255, 255, 255, 255, 255, 255, 255, 3, 8, 255, 255, 255, 255, 255,
        255, 9, 10, 3, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 11, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 12,
        13, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 14, 255, 7,
        255, 255, 255, 255, 255, 255, 255, 15, 255, 255, 255, 9, 255, 255, 16, 9, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 17, 255, 18, 3, 255, 255, 9, 255, 255, 255,
        255, 255, 255, 255, 6, 7, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 19, 255, 255,
        255, 255, 20, 255, 21, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 22, 255, 23, 255, 255, 17,
        255, 255, 255, 255, 255, 255, 255, 24, 255, 255, 255, 255, 255, 255, 255, 255, 25, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 19, 255, 255, 255, 255, 255, 255, 255, 255, 255, 26,
        255, 255, 255, 255, 255, 255, 255, 255, 19, 255, 255, 255, 27, 255, 255, 255, 255, 255, 28, 255,
        255, 29, 255, 255, 255, 255, 255, 255, 255, 255, 3, 255, 30, 255, 31, 32, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 33, 255, 255, 255, 255, 20, 255, 21, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 34, 35, 255, 255, 255, 255, 255, 255, 255, 255, 255, 36, 255, 255,
        255, 255, 37, 255, 255, 255, 255, 255, 255, 255, 37, 255, 255, 255, 25, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 38, 255, 255, 255, 255, 17, 38, 255, 255, 255, 39, 255, 9, 255, 255,
        255, 40, 255, 255, 255, 255, 255, 21, 255, 255, 255, 255, 255, 255, 41, 255, 255, 255, 255, 255,
        255, 255,
    ],
    ty_off: &[
        69, 83, 124, 211, 223, 419, 514, 531, 602, 674, 686, 868, 1029, 1045, 1187, 1234, 1302, 1435, 1460, 1590,
        1624, 1637, 1754, 1770, 1865, 1939, 2109, 2191, 2236, 2278, 2392, 2441, 2454, 2527, 2636, 2653, 2754, 2792, 2900, 2930,
        2986, 3084,
    ],
    ty_len: &[
        7, 9, 5, 6, 9, 7, 13, 11, 8, 6, 13, 12, 12, 8, 6, 12, 13, 4, 11, 4,
        7, 8, 5, 4, 26, 10, 18, 15, 14, 12, 37, 13, 15, 14, 13, 17, 9, 10, 5, 12,
        7, 11,
    ],
    spec_name_off: &[
        0, 51, 501, 576, 652, 732, 805, 850, 913, 963, 1010, 1067, 1089, 1138, 1169, 1283, 1392, 1439, 1516, 1543,
        1575, 1607, 1658, 1679, 1803, 1817, 1830, 1901, 1957, 1980, 1993, 2036, 2047, 2068, 2158, 2170, 2216, 2250, 2304, 2330,
        2348, 2469, 2498, 2511, 2563, 2604, 2617, 2743, 2763, 2836, 2859, 2905, 2919, 2969, 3025,
    ],
    spec_name_len: &[
        12, 10, 13, 13, 12, 15, 11, 15, 18, 19, 15, 14, 15, 15, 12, 15, 16, 12, 12, 17,
        11, 12, 14, 13, 14, 13, 15, 13, 19, 13, 19, 11, 18, 21, 12, 16, 13, 22, 19, 18,
        13, 13, 13, 16, 14, 13, 12, 11, 22, 23, 11, 14, 11, 12, 18,
    ],
    spec_base: &[
        23, 23, 23, 1, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 1, 23, 23,
        23, 23, 23, 255, 17, 23, 23, 23, 23, 17, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23,
        1, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23, 23,
    ],
    spec_start: &[
        0, 6, 62, 73, 80, 88, 96, 101, 105, 113, 119, 125, 127, 133, 137, 154, 164, 172, 181, 183,
        195, 202, 209, 211, 243, 243, 244, 251, 260, 261, 262, 267, 272, 278, 285, 292, 296, 301, 304, 306,
        309, 316, 325, 325, 330, 343, 346, 357, 362, 370, 373, 390, 395, 401, 411, 422,
    ],
    unpacked: std::sync::OnceLock::new(),
};

/// `UiBadgeProps`.
pub static UI_BADGE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 0);

/// `UiBoxProps`.
pub static UI_BOX_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 1);

/// `UiButtonProps`.
pub static UI_BUTTON_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 2);

/// `UiCanvasProps`.
pub static UI_CANVAS_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 3);

/// `UiChartProps`.
pub static UI_CHART_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 4);

/// `UiCheckboxProps`.
pub static UI_CHECKBOX_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 5);

/// `UiCodeProps`.
pub static UI_CODE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 6);

/// `UiCodeViewProps`.
pub static UI_CODE_VIEW_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 7);

/// `UiCollapsibleProps`.
pub static UI_COLLAPSIBLE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 8);

/// `UiDialogHeaderProps`.
pub static UI_DIALOG_HEADER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 9);

/// `UiDiffViewProps`.
pub static UI_DIFF_VIEW_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 10);

/// `UiDividerProps`.
pub static UI_DIVIDER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 11);

/// `UiDragItemProps`.
pub static UI_DRAG_ITEM_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 12);

/// `UiDropZoneProps`.
pub static UI_DROP_ZONE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 13);

/// `UiFieldProps`.
pub static UI_FIELD_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 14);

/// `UiFileTreeProps`.
pub static UI_FILE_TREE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 15);

/// `UiFlyoutRowProps`.
pub static UI_FLYOUT_ROW_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 16);

/// `UiFrameProps`.
pub static UI_FRAME_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 17);

/// `UiGenUiProps`.
pub static UI_GEN_UI_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 18);

/// `UiIconButtonProps`.
pub static UI_ICON_BUTTON_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 19);

/// `UiIconProps`.
pub static UI_ICON_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 20);

/// `UiImageProps`.
pub static UI_IMAGE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 21);

/// `UiKeybindProps`.
pub static UI_KEYBIND_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 22);

/// `UiLayoutProps`.
pub static UI_LAYOUT_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 23);

/// `UiListboxProps`.
pub static UI_LISTBOX_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 24);

/// `UiLoaderProps`.
pub static UI_LOADER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 25);

/// `UiMarkdownProps`.
pub static UI_MARKDOWN_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 26);

/// `UiMetricProps`.
pub static UI_METRIC_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 27);

/// `UiOpenInButtonProps`.
pub static UI_OPEN_IN_BUTTON_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 28);

/// `UiOptionProps`.
pub static UI_OPTION_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 29);

/// `UiPanelSidebarProps`.
pub static UI_PANEL_SIDEBAR_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 30);

/// `UiPillProps`.
pub static UI_PILL_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 31);

/// `UiProgressBarProps`.
pub static UI_PROGRESS_BAR_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 32);

/// `UiProgressCircleProps`.
pub static UI_PROGRESS_CIRCLE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 33);

/// `UiRadioProps`.
pub static UI_RADIO_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 34);

/// `UiSegmentedProps`.
pub static UI_SEGMENTED_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 35);

/// `UiSelectProps`.
pub static UI_SELECT_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 36);

/// `UiServerIndicatorProps`.
pub static UI_SERVER_INDICATOR_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 37);

/// `UiSettingsListProps`.
pub static UI_SETTINGS_LIST_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 38);

/// `UiSettingsRowProps`.
pub static UI_SETTINGS_ROW_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 39);

/// `UiShaderProps`.
pub static UI_SHADER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 40);

/// `UiSliderProps`.
pub static UI_SLIDER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 41);

/// `UiSpacerProps`.
pub static UI_SPACER_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 42);

/// `UiSplitPaneProps`.
pub static UI_SPLIT_PANE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 43);

/// `UiSurfaceProps`.
pub static UI_SURFACE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 44);

/// `UiSwitchProps`.
pub static UI_SWITCH_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 45);

/// `UiTableProps`.
pub static UI_TABLE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 46);

/// `UiTabsProps`.
pub static UI_TABS_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 47);

/// `UiTerminalSurfaceProps`.
pub static UI_TERMINAL_SURFACE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 48);

/// `UiTerminalTabLabelProps`.
pub static UI_TERMINAL_TAB_LABEL_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 49);

/// `UiTextProps`.
pub static UI_TEXT_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 50);

/// `UiTooltipProps`.
pub static UI_TOOLTIP_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 51);

/// `UiTreeProps`.
pub static UI_TREE_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 52);

/// `UiVideoProps`.
pub static UI_VIDEO_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 53);

/// `UiVirtualListProps`.
pub static UI_VIRTUAL_LIST_PROPS: PropsSpec = PropsSpec::packed(&PACKED_PROPS, 54);
