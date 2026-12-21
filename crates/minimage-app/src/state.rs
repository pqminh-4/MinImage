use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{canvas, image as iced_image};
use iced::window;
use minimage_core::ai::models::{AiDownloadProgress, AiModelStatus};
use minimage_core::ai::session::AiSessionManager;
use minimage_core::ai::sharpen_sr::{AiTileProgress, SharpenMode};
use minimage_core::batch::encoder::{EncodeOptions, OutputFormat};
use minimage_core::batch::pipeline::{BatchItemProgress, BatchSummary};
use minimage_core::cache::frame_cache::SharedFrameCache;
use minimage_core::cache::prefetch::PrefetchManager;
use minimage_core::cache::thumb_cache::ThumbCache;
use minimage_core::decoder::types::{DecodedFrame, PsdLayerSummary};
use minimage_core::folder::FolderItemEntry;
use minimage_core::gpu::engine::{DevelopParams, GpuEngine, HistogramData, MatteCompositeOptions};
use minimage_core::gpu::probe::GpuEngineInfo;
use minimage_core::metadata::reader::MetadataSummary;
use minimage_core::metadata::scrubber::ScrubResult;
use minimage_core::platform::file_assoc::FileAssociationReport;
use minimage_core::updater::{UpdateCheckOutcome, UpdateDownloadProgress, UpdateReleaseInfo};
use parking_lot::Mutex;

use crate::i18n::AppPrefs;
use crate::viewport::camera::SpringCamera;
use crate::viewport::shader_widget::{GlassRegion, ViewportEvent};

/// 5-icon detached left crystal dock matching Demo 3 (Aero Prism).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTool {
    Viewer,
    AiCutout,
    AiSharpen,
    BatchLab,
    PrivacyShield,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    Settings,
    AiModels,
    CommandPalette,
    ConfirmDelete,
    Update,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate(String),
    Available(UpdateReleaseInfo),
    Downloading {
        info: UpdateReleaseInfo,
        progress: UpdateDownloadProgress,
    },
    ReadyToInstall {
        info: UpdateReleaseInfo,
        installer_path: PathBuf,
    },
    Installing,
    Error(String),
}

#[derive(Debug, Clone)]
pub enum UpdateDownloadStreamEvent {
    Progress(UpdateDownloadProgress),
    Done(Result<PathBuf, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    DefaultApps,
    Performance,
    General,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchPreset {
    WebBalanced,
    AvifMaxSave,
    Social2k,
    LosslessPng,
}

#[derive(Debug, Clone)]
pub struct ToastNotice {
    pub message: String,
    pub is_error: bool,
    pub created_at: Instant,
}

/// Commands pushed asynchronously from Windows Single-Instance Named Pipe or System Tray.
#[derive(Debug, Clone)]
pub enum ExternalSignal {
    OpenPath(PathBuf),
    FocusWindow,
    ExitApp,
}

#[derive(Debug, Clone)]
pub enum BatchStreamEvent {
    Item(BatchItemProgress),
    Done(Result<BatchSummary, String>),
}

#[derive(Debug, Clone)]
pub enum AiSharpenStreamEvent {
    Tile(AiTileProgress),
    Done(Result<AiSharpenDonePayload, String>),
}

#[derive(Debug, Clone)]
pub struct AiSharpenDonePayload {
    pub frame: Arc<DecodedFrame>,
    pub inference_ms: f64,
    pub provider_label: String,
    pub tiles: usize,
}

#[derive(Debug, Clone)]
pub struct AiCutoutDonePayload {
    pub mask: Arc<Vec<u8>>,
    pub composited: Arc<DecodedFrame>,
    pub inference_ms: f64,
    pub provider_label: String,
    pub model_name: String,
}

#[derive(Debug, Clone)]
pub enum ModelDownloadStreamEvent {
    Progress(AiDownloadProgress),
    Done(Result<AiModelStatus, String>),
}

#[derive(Debug, Clone)]
pub struct OpenImageResult {
    pub path: PathBuf,
    pub frame: Arc<DecodedFrame>,
    pub has_stage2_raw: bool,
    pub psd_layers: Option<Vec<PsdLayerSummary>>,
}

#[derive(Debug, Clone)]
pub struct CompressionPreviewPayload {
    pub preview_frame: Arc<DecodedFrame>,
    pub original_bytes: u64,
    pub compressed_bytes: u64,
    pub format_label: String,
}

/// Shared non-UI backend services (lock-free or short-lock across tokio worker threads).
pub struct BackendServices {
    pub frame_cache: SharedFrameCache,
    pub thumb_cache: Option<Arc<ThumbCache>>,
    pub prefetch: Arc<PrefetchManager>,
    pub gpu_engine: Arc<Mutex<Option<Arc<GpuEngine>>>>,
    pub ai_sessions: Arc<Mutex<AiSessionManager>>,
    pub models_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Window & Lifecycle
    WindowIdResolved(Option<window::Id>),
    BackdropApplied(minstudio_ui::BackdropStatus),
    ScaleFactorResolved(f32),
    WindowEvent(window::Id, window::Event),
    External(ExternalSignal),
    KeyEvent(iced::keyboard::Event),
    AnimationTick(Instant),
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    ToggleFullscreen,
    GoHome,
    CloseWindowRequested,
    ForceQuit,

    // MinDesign v3.1 VisionOS Theme, Floating Dock & Live Glass Settings
    SetThemeMode(minstudio_ui::ThemeMode),
    #[allow(dead_code)]
    CycleThemeMode,
    ToggleGlassPopover,
    ApplyGlassSettings(minstudio_ui::GlassSettings),
    SetBackdropFrost(f32),
    SetMenuFrost(f32),
    SetBackdropBlurMode(minstudio_ui::BackdropBlurMode),
    DockHover(bool),
    ToggleDockPin,

    // Background warmup completions
    GpuReady(GpuEngineInfo),
    AssocReportLoaded(Result<FileAssociationReport, String>),
    AiModelsLoaded(Vec<AiModelStatus>),

    // Viewport interaction
    Viewport(ViewportEvent),
    CycleFitMode,
    ZoomActual100,
    ZoomStep(f32),
    RotateCw,
    FlipHorizontal,
    ToggleSplitCompare,
    ToggleClippingWarn,

    // File navigation & opening
    PickImageDialog,
    PickFolderDialog,
    OpenPath(PathBuf),
    ImageDecoded(u64, Result<OpenImageResult, String>),
    RawStage2Ready(u64, PathBuf, Result<Arc<DecodedFrame>, String>),
    MetadataReady(PathBuf, Box<Result<MetadataSummary, String>>),
    HistogramReady(u64, HistogramData),
    FolderScanned(u64, PathBuf, Vec<FolderItemEntry>),
    ThumbLoaded(PathBuf, Result<(u32, u32, Vec<u8>), String>),
    StepPhoto(isize),
    RevealInExplorer,
    RequestDeleteCurrent,
    ConfirmDeleteCurrent,
    MoveCurrentToRecycleBin,
    RecycleDone(Result<PathBuf, String>),

    // Navigation & panels
    SelectDockTool(DockTool),
    ToggleRightPanel,
    ToggleFilmstrip,
    ToggleMorePopover,
    ClosePopovers,
    OpenModal(ModalKind),
    OpenSettingsOnTab(SettingsTab),
    CloseModal,
    SelectSettingsTab(SettingsTab),
    ToggleLanguage,

    // Non-destructive DX12 Develop
    SetExposure(f32),
    SetContrast(f32),
    SetHighlights(f32),
    SetShadows(f32),
    SetTemperature(f32),
    SetTint(f32),
    SetSaturation(f32),
    SetVibrance(f32),
    SetVignette(f32),
    ResetDevelop,
    TogglePsdLayer(usize),
    PsdRendered(u64, PathBuf, Result<Arc<DecodedFrame>, String>),

    // Clean Copy & Export
    CopyCleanToClipboard,
    CopyCleanDone(Result<String, String>),
    SaveCleanPngDialog,
    SaveCleanDone(Result<String, String>),

    // Offline AI Studio (Remove BG & Sharpen/SR)
    SelectCutoutModel(String),
    SetBackdropMode(u32),
    SetBackdropSolidColor([f32; 4]),
    SetMatteFeather(f32),
    SetMatteEdgeShift(f32),
    SetMatteDecontam(f32),
    SetMatteBokeh(f32),
    RunAiRemoveBg,
    AiRemoveBgDone(u64, PathBuf, Result<AiCutoutDonePayload, String>),
    AiMatteRecomposited(u64, PathBuf, Result<Arc<DecodedFrame>, String>),
    SetSharpenMode(SharpenMode),
    SetSharpenStrength(f32),
    RunAiSharpen,
    RunOpticalSharpen,
    CancelAiJob,
    AiSharpenStream(u64, PathBuf, AiSharpenStreamEvent),
    ClearAiPreview,

    // AI Model Manager
    DownloadAiModel(String),
    CancelAiModelDownload(String),
    ModelDownloadStream(String, ModelDownloadStreamEvent),
    ImportLocalOnnxDialog(String),
    ImportLocalOnnxDone(Result<AiModelStatus, String>),
    DeleteAiModel(String),
    DeleteAiModelDone(Result<String, String>),

    // Batch Lab (Rayon WebP/AVIF/JPEG/PNG)
    BatchAddFilesDialog,
    BatchFilesPicked(Vec<PathBuf>),
    BatchAddFolderDialog,
    BatchUseCurrentFolder,
    BatchRemoveFile(usize),
    BatchClearFiles,
    BatchApplyPreset(BatchPreset),
    BatchSetFormat(OutputFormat),
    BatchSetQuality(f32),
    BatchSetAvifSpeed(u8),
    BatchSetMaxDim(Option<u32>),
    BatchSetSuffix(String),
    BatchToggleLossless(bool),
    BatchToggleOverwrite(bool),
    BatchToggleRecursive(bool),
    BatchToggleFullRaw(bool),
    BatchToggleStripMetadata(bool),
    BatchPickOutputDirDialog,
    BatchOutputDirPicked(Option<PathBuf>),
    BatchRunPreview,
    BatchPreviewReady(u64, PathBuf, Result<CompressionPreviewPayload, String>),
    BatchStart,
    BatchCancel,
    BatchStream(BatchStreamEvent),

    // Privacy Shield (Lossless EXIF/GPS scrub)
    ScrubCurrentFile(bool), // overwrite
    ScrubCurrentDone(u64, PathBuf, Result<ScrubResult, String>),
    PrivacyPickFilesDialog,
    PrivacyFilesPicked(Vec<PathBuf>),
    PrivacyTogglePreserveIcc(bool),
    PrivacyToggleBulkOverwrite(bool),
    PrivacyToggleShowTags,
    PrivacyRunBulk,
    PrivacyBulkDone(Vec<Result<ScrubResult, String>>),

    // Settings & Windows 11 Default Apps
    RegisterAndOpenDefaultApps,
    UnregisterFileAssociations,
    UnregisterAssocDone(Result<(), String>),
    PromptNativeExtPicker(String),
    PromptNativeExtDone(Result<(), String>),
    RefreshAssocStatus,
    ToggleShowAllFormats,
    SetCacheBudgetMb(usize),
    ClearThumbCache,
    ClearThumbCacheDone(Result<(), String>),
    ToggleAiPreferDirectml(bool),
    UnloadAiSessions,
    ToggleKeepInTray(bool),
    ToggleFullBleedDefault(bool),

    // Command Palette
    CommandPaletteQueryChanged(String),
    CommandPaletteMove(isize),
    ExecuteCommandIndex(usize),

    // Toast dismiss
    DismissToast,
    ToastExpired(u64),

    // Auto-Updater (GitHub Releases + latest.json + Silent NSIS)
    AutoCheckUpdateTrigger,
    CheckForUpdatesManual,
    UpdateCheckFinished {
        manual: bool,
        result: Result<UpdateCheckOutcome, String>,
    },
    StartUpdateDownload,
    CancelUpdateDownload,
    UpdateDownloadStream(UpdateDownloadStreamEvent),
    InstallDownloadedUpdate,
    SkipUpdateVersion(String),
    OpenReleasePage(String),
    ToggleAutoCheckUpdates(bool),

    // Optional visual QA screenshot capture (only triggered via --qa-capture)
    QaCaptureTrigger,
    QaScreenshotCaptured(window::Screenshot),
}

/// Exact logical geometry for all floating VisionOS panels (shared by WGSL frosted glass & Iced layout).
#[derive(Debug, Clone, Copy)]
pub struct AeroLayoutMetrics {
    pub win_w: f32,
    pub win_h: f32,
    pub island_w: f32,
    pub island_h: f32,
    pub island_y: f32,
    pub dock_x: f32,
    pub dock_w: f32,
    pub dock_h: f32,
    pub right_w: f32,
    pub right_h: f32,
    pub right_margin: f32,
    pub capsule_w: f32,
    pub capsule_h: f32,
    pub capsule_bottom: f32,
    pub strip_w: f32,
    pub strip_h: f32,
    pub strip_bottom: f32,
    pub center_w: f32,
    pub center_h: f32,
}

pub struct MinImageApp {
    pub services: Arc<BackendServices>,
    pub window_id: Option<window::Id>,
    pub win_size: (f32, f32),
    pub is_fullscreen: bool,
    pub tray_available: bool,
    pub prefs: AppPrefs,
    pub started_at: Instant,
    pub last_tick_at: Option<Instant>,
    pub estimated_fps: u32,

    // Active image & folder
    pub current_path: Option<PathBuf>,
    pub base_frame: Option<(u64, Arc<DecodedFrame>)>,
    pub after_frame: Option<(u64, Arc<DecodedFrame>)>,
    pub after_label: Option<String>,
    pub frame_seq: u64,
    pub open_seq: u64,
    pub folder_seq: u64,
    pub psd_seq: u64,
    pub matte_seq: u64,
    pub matte_inflight: bool,
    pub matte_dirty: bool,
    pub ai_seq: u64,
    pub batch_preview_seq: u64,
    pub batch_preview_busy: bool,
    pub scrub_seq: u64,
    pub histogram_seq: u64,
    pub is_decoding: bool,
    pub is_raw_stage2_pending: bool,
    pub metadata: Option<MetadataSummary>,
    pub histogram: Option<HistogramData>,
    pub histogram_cache: canvas::Cache,
    pub psd_layers: Vec<PsdLayerSummary>,
    pub folder_dir: Option<PathBuf>,
    pub folder_entries: Vec<FolderItemEntry>,
    pub folder_index: usize,
    pub thumb_handles: HashMap<PathBuf, iced_image::Handle>,
    pub thumb_inflight: HashSet<PathBuf>,
    pub thumb_failed: HashSet<PathBuf>,

    // Viewport camera & live develop
    pub camera: SpringCamera,
    pub develop: DevelopParams,
    pub split_active: bool,
    pub split_x: f32,
    pub clipping_warn: bool,

    // UI navigation & overlays (MinDesign v3.2 — Option 2: Ultra-Minimal Focus)
    pub layout_preset: minstudio_ui::LayoutPreset,
    pub active_tool: DockTool,
    pub right_panel_open: bool,
    pub show_filmstrip: bool,
    pub show_more_popover: bool,
    pub show_glass_popover: bool,
    pub dock_state: minstudio_ui::FloatingDockState,
    pub theme_mode: minstudio_ui::ThemeMode,
    pub backdrop_status: minstudio_ui::BackdropStatus,
    pub glass: minstudio_ui::GlassSettings,
    pub modal: Option<ModalKind>,
    pub pending_delete: Option<PathBuf>,
    pub settings_tab: SettingsTab,
    pub show_all_42_formats: bool,
    pub command_query: String,
    pub command_selected_idx: usize,
    pub toast: Option<ToastNotice>,
    pub toast_seq: u64,

    // GPU & Default Apps diagnostics
    pub gpu_info: Option<GpuEngineInfo>,
    pub assoc_report: Option<FileAssociationReport>,

    // Offline AI Studio state
    pub ai_models: Vec<AiModelStatus>,
    pub ai_downloading: HashMap<String, AiDownloadProgress>,
    pub ai_download_cancels: HashMap<String, Arc<AtomicBool>>,
    pub cutout_model_id: String,
    pub matte_opts: MatteCompositeOptions,
    pub last_cutout_mask: Option<(PathBuf, Arc<Vec<u8>>)>,
    pub sharpen_mode: SharpenMode,
    pub sharpen_strength: f32,
    pub ai_busy: bool,
    pub ai_progress: Option<AiTileProgress>,
    pub ai_cancel: Option<Arc<AtomicBool>>,
    pub ai_provider_badge: String,
    pub ai_prefer_directml: bool,
    pub ai_last_ms: Option<f64>,

    // Batch Lab state
    pub batch_files: Vec<PathBuf>,
    pub batch_encode: EncodeOptions,
    pub batch_output_dir: Option<PathBuf>,
    pub batch_suffix: String,
    pub batch_overwrite: bool,
    pub batch_recursive: bool,
    pub batch_full_raw: bool,
    pub batch_busy: bool,
    pub batch_done_count: usize,
    pub batch_total_count: usize,
    pub batch_summary: Option<BatchSummary>,
    pub batch_cancel: Option<Arc<AtomicBool>>,
    pub batch_preview_stats: Option<(u64, u64, String)>,

    // Privacy Shield bulk state
    pub privacy_bulk_files: Vec<PathBuf>,
    pub privacy_preserve_icc: bool,
    pub privacy_bulk_overwrite: bool,
    pub privacy_show_tags: bool,
    pub privacy_busy: bool,
    pub privacy_last_scrub: Option<ScrubResult>,
    pub privacy_bulk_results: Vec<Result<ScrubResult, String>>,

    // Auto-Updater state
    pub update_status: UpdateStatus,
    pub update_cancel: Option<Arc<AtomicBool>>,

    // Optional automated DX12 visual QA capture
    pub qa_capture_path: Option<PathBuf>,
}

impl MinImageApp {
    pub fn next_frame_id(&mut self) -> u64 {
        self.frame_seq += 1;
        self.frame_seq
    }

    pub fn has_image(&self) -> bool {
        self.base_frame.is_some()
    }

    pub fn studio_theme(&self) -> minstudio_ui::StudioTheme {
        crate::theme::minimage_studio_theme_for(self.theme_mode, self.backdrop_status, self.glass)
    }

    #[allow(dead_code)]
    pub fn is_dock_expanded(&self) -> bool {
        self.dock_state.is_expanded()
    }

    /// Backdrop alpha for Welcome / non-photo darkroom surround when see-through DWM Acrylic/ClearGlass is active.
    pub fn see_through_backdrop_alpha(&self) -> f32 {
        let ms = self.studio_theme();
        if ms.is_translucent && ms.backdrop_active {
            // Map user's backdrop_frost (0.0..1.0) to clean glass veil (0.14..0.88)
            0.14 + self.glass.backdrop_frost.clamp(0.0, 1.0) * 0.74
        } else {
            1.0
        }
    }

    pub fn layout_metrics(&self) -> AeroLayoutMetrics {
        let win_w = self.win_size.0.max(640.0);
        let win_h = self.win_size.1.max(460.0);

        let has_extra_badges = self.ai_busy
            || self.batch_busy
            || self.is_decoding
            || self.is_raw_stage2_pending
            || self.metadata.as_ref().is_some_and(|md| md.has_gps);
        let desired_island_w: f32 = if has_extra_badges { 540.0 } else { 496.0 };
        // Keep clear of top-left brand (~210px) and top-right win_controls (~340px) on narrow windows
        let island_w = desired_island_w.min((win_w - 420.0).max(240.0));
        let island_h = 38.0;
        let island_y = 12.0;

        let dock_x = 16.0;
        let dock_w = self.dock_state.width;
        let dock_h = if self.dock_state.width >= 118.0 {
            326.0
        } else {
            278.0
        };

        let right_w = match self.active_tool {
            DockTool::BatchLab => 336.0,
            _ => 314.0,
        };
        let desired_right_h = match self.active_tool {
            DockTool::AiCutout => 468.0,
            DockTool::AiSharpen => 432.0,
            DockTool::Viewer => (win_h - 144.0).clamp(380.0, 584.0),
            DockTool::BatchLab => (win_h - 144.0).clamp(400.0, 592.0),
            DockTool::PrivacyShield => (win_h - 156.0).clamp(360.0, 536.0),
        };
        let right_h = desired_right_h.min((win_h - 128.0).max(260.0));
        let right_margin = 18.0;

        let desired_cap_w: f32 = if self.folder_entries.len() > 1 {
            500.0
        } else {
            440.0
        };
        let capsule_w = desired_cap_w.min((win_w - 48.0).max(300.0));
        let capsule_h = 48.0;
        let capsule_bottom = 18.0;

        let strip_w = (win_w - 180.0).clamp(340.0, 820.0);
        let strip_h = 82.0;
        let strip_bottom = capsule_bottom + capsule_h + 12.0;

        let (center_w, center_h) = match self.modal {
            Some(ModalKind::Settings) => (
                (win_w - 72.0).clamp(480.0, 720.0),
                (win_h - 72.0).clamp(380.0, 560.0),
            ),
            Some(ModalKind::AiModels) => (
                (win_w - 72.0).clamp(460.0, 640.0),
                (win_h - 72.0).clamp(360.0, 500.0),
            ),
            Some(ModalKind::CommandPalette) => (
                (win_w - 72.0).clamp(400.0, 520.0),
                (win_h - 96.0).clamp(300.0, 420.0),
            ),
            Some(ModalKind::ConfirmDelete) => (
                (win_w - 72.0).clamp(340.0, 430.0),
                210.0,
            ),
            Some(ModalKind::Update) => (
                (win_w - 72.0).clamp(440.0, 560.0),
                (win_h - 80.0).clamp(340.0, 440.0),
            ),
            None => (
                (win_w - 64.0).clamp(440.0, 560.0),
                (win_h - 80.0).clamp(310.0, 400.0),
            ),
        };

        AeroLayoutMetrics {
            win_w,
            win_h,
            island_w,
            island_h,
            island_y,
            dock_x,
            dock_w,
            dock_h,
            right_w,
            right_h,
            right_margin,
            capsule_w,
            capsule_h,
            capsule_bottom,
            strip_w,
            strip_h,
            strip_bottom,
            center_w,
            center_h,
        }
    }

    /// Computes hit-test exclusion & optional WGSL frosted glass SDF rectangles matching Iced's
    /// floating Option 2 (Ultra-Minimal Focus) overlays.
    ///
    /// Note: Option 2 panels styled natively by `minstudio-ui` (`focus_island_style`,
    /// `floating_dock_style_expanded`, `bottom_dock_style`, `focus_floating_inspector_style`,
    /// `focus_hero_stage_style`) set `blur_backdrop = false` so they stay razor-sharp across all
    /// 5 ThemeModes without double-border overlap while still shielding mouse/wheel input from
    /// bleeding into the 100% opaque DX12 photo viewport.
    pub fn compute_glass_regions(&self) -> [GlassRegion; 6] {
        let m = self.layout_metrics();
        let mut regions = [GlassRegion::default(); 6];
        let has_img = self.has_image();

        let menu_frost = self.glass.menu_expanded_frost.clamp(0.65, 0.98);
        let card_tint = (0.36 + (menu_frost - 0.65) * 0.95).clamp(0.36, 0.74);

        // 0: Top-center Dynamic Island (styled by `focus_dynamic_island` / `focus_island_style`)
        if self.modal.is_none() && (has_img || self.batch_busy || self.ai_busy || self.is_decoding) {
            regions[0] = GlassRegion {
                x: (m.win_w - m.island_w) * 0.5,
                y: m.island_y,
                w: m.island_w,
                h: m.island_h,
                radius: m.island_h * 0.5,
                tint_alpha: card_tint,
                active: true,
                bright: true,
                blur_backdrop: false,
            };
        }

        // 1: Slim Left Hover-Expand Pill Dock (`FloatingDockState::compact_minimal()`)
        if self.modal.is_none() {
            regions[1] = GlassRegion {
                x: m.dock_x,
                y: (m.win_h - m.dock_h) * 0.5,
                w: m.dock_w,
                h: m.dock_h,
                radius: 30.0,
                tint_alpha: (card_tint + 0.04).min(0.76),
                active: true,
                bright: false,
                blur_backdrop: false,
            };
        }

        // 2: On-demand Right Floating Glass Inspector / AI / Batch / Privacy Card
        if self.right_panel_open && self.modal.is_none() {
            regions[2] = GlassRegion {
                x: m.win_w - m.right_margin - m.right_w,
                y: (m.win_h - m.right_h) * 0.5,
                w: m.right_w,
                h: m.right_h,
                radius: 24.0,
                tint_alpha: (card_tint + 0.06).min(0.78),
                active: true,
                bright: true,
                blur_backdrop: false,
            };
        }

        // 3: Featherlight Bottom Floating Action Dock (`bottom_action_dock`)
        if self.modal.is_none() && has_img {
            regions[3] = GlassRegion {
                x: (m.win_w - m.capsule_w) * 0.5,
                y: m.win_h - m.capsule_bottom - m.capsule_h,
                w: m.capsule_w,
                h: m.capsule_h,
                radius: m.capsule_h * 0.5,
                tint_alpha: (card_tint + 0.04).min(0.76),
                active: true,
                bright: false,
                blur_backdrop: false,
            };
        }

        // 4: Collapsible Filmstrip glass strip (retains real-time GPU frosted blur)
        if has_img && self.show_filmstrip && !self.folder_entries.is_empty() && self.modal.is_none()
        {
            regions[4] = GlassRegion {
                x: (m.win_w - m.strip_w) * 0.5,
                y: m.win_h - m.strip_bottom - m.strip_h,
                w: m.strip_w,
                h: m.strip_h,
                radius: 20.0,
                tint_alpha: (card_tint + 0.08).min(0.78),
                active: true,
                bright: false,
                blur_backdrop: true,
            };
        }

        // 5: Centered Modal (retains real-time GPU frosted blur); Welcome uses `focus_stage_frame`
        if self.modal.is_some() {
            regions[5] = GlassRegion {
                x: (m.win_w - m.center_w) * 0.5,
                y: (m.win_h - m.center_h) * 0.5,
                w: m.center_w,
                h: m.center_h,
                radius: 24.0,
                tint_alpha: (0.68 + (menu_frost - 0.65) * 0.30).clamp(0.68, 0.84),
                active: true,
                bright: true,
                blur_backdrop: true,
            };
        }

        regions
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) -> u64 {
        self.toast_seq += 1;
        self.toast = Some(ToastNotice {
            message: msg.into(),
            is_error,
            created_at: Instant::now(),
        });
        self.toast_seq
    }

    /// Frame targeted by Copy Clean / Save Clean PNG: ALWAYS prefers active AI/preview result
    /// (`after_frame`) even when Split Compare curtain is enabled!
    pub fn export_target_frame(&self) -> Option<&Arc<DecodedFrame>> {
        if let Some((_, f)) = &self.after_frame {
            return Some(f);
        }
        self.base_frame.as_ref().map(|(_, f)| f)
    }

    pub fn is_develop_modified(&self) -> bool {
        self.develop.exposure.abs() > 0.001
            || self.develop.contrast.abs() > 0.001
            || self.develop.highlights.abs() > 0.001
            || self.develop.shadows.abs() > 0.001
            || self.develop.temperature.abs() > 0.001
            || self.develop.tint.abs() > 0.001
            || self.develop.saturation.abs() > 0.001
            || self.develop.vibrance.abs() > 0.001
            || self.develop.vignette.abs() > 0.001
    }
}
