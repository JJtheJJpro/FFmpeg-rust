//! Logging levels, contexts, formatting and the default stderr sink.
//!
//! Rust counterpart of `libavutil/log.c` and `libavutil/log.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/log.c` in the original tree for the full notice.
//!
//! The C API passes a pointer to an object whose first field is an `AVClass`,
//! plus a `va_list` and a caller-owned line buffer. This port takes a static
//! [`LogContext`], `core::fmt::Arguments` and byte slices. The context carries
//! the class name, category, parent and log-level offset directly, so no object
//! layout or pointer arithmetic is needed.
//!
//! The port writes plain UTF-8 text to stderr. It does not emit ANSI colors or
//! change Windows console attributes. The parent and item prefixes omit the C
//! pointer value. Repeated-message suppression works as in the original, but
//! the interim `Last message repeated` line shown on a terminal is omitted; the
//! final count is still printed. Time and date prefixes use the Windows CRT
//! helpers; other targets emit no time prefix.

use core::fmt::Arguments;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// `AV_LOG_QUIET`: print no output.
pub const AV_LOG_QUIET: i32 = -8;
/// `AV_LOG_PANIC`.
pub const AV_LOG_PANIC: i32 = 0;
/// `AV_LOG_FATAL`.
pub const AV_LOG_FATAL: i32 = 8;
/// `AV_LOG_ERROR`.
pub const AV_LOG_ERROR: i32 = 16;
/// `AV_LOG_WARNING`.
pub const AV_LOG_WARNING: i32 = 24;
/// `AV_LOG_INFO`.
pub const AV_LOG_INFO: i32 = 32;
/// `AV_LOG_VERBOSE`.
pub const AV_LOG_VERBOSE: i32 = 40;
/// `AV_LOG_DEBUG`.
pub const AV_LOG_DEBUG: i32 = 48;
/// `AV_LOG_TRACE`.
pub const AV_LOG_TRACE: i32 = 56;
/// `AV_LOG_MAX_OFFSET`: the offset from quiet to trace.
pub const AV_LOG_MAX_OFFSET: i32 = AV_LOG_TRACE - AV_LOG_QUIET;

/// `AV_LOG_SKIP_REPEATED`.
pub const AV_LOG_SKIP_REPEATED: i32 = 1;
/// `AV_LOG_PRINT_LEVEL`.
pub const AV_LOG_PRINT_LEVEL: i32 = 2;
/// `AV_LOG_PRINT_TIME`.
pub const AV_LOG_PRINT_TIME: i32 = 4;
/// `AV_LOG_PRINT_DATETIME`.
pub const AV_LOG_PRINT_DATETIME: i32 = 8;

/// `AV_CLASS_CATEGORY_NA`.
pub const AV_CLASS_CATEGORY_NA: i32 = 0;
/// `AV_CLASS_CATEGORY_INPUT`.
pub const AV_CLASS_CATEGORY_INPUT: i32 = 1;
/// `AV_CLASS_CATEGORY_OUTPUT`.
pub const AV_CLASS_CATEGORY_OUTPUT: i32 = 2;
/// `AV_CLASS_CATEGORY_MUXER`.
pub const AV_CLASS_CATEGORY_MUXER: i32 = 3;
/// `AV_CLASS_CATEGORY_DEMUXER`.
pub const AV_CLASS_CATEGORY_DEMUXER: i32 = 4;
/// `AV_CLASS_CATEGORY_ENCODER`.
pub const AV_CLASS_CATEGORY_ENCODER: i32 = 5;
/// `AV_CLASS_CATEGORY_DECODER`.
pub const AV_CLASS_CATEGORY_DECODER: i32 = 6;
/// `AV_CLASS_CATEGORY_FILTER`.
pub const AV_CLASS_CATEGORY_FILTER: i32 = 7;
/// `AV_CLASS_CATEGORY_BITSTREAM_FILTER`.
pub const AV_CLASS_CATEGORY_BITSTREAM_FILTER: i32 = 8;
/// `AV_CLASS_CATEGORY_SWSCALER`.
pub const AV_CLASS_CATEGORY_SWSCALER: i32 = 9;
/// `AV_CLASS_CATEGORY_SWRESAMPLER`.
pub const AV_CLASS_CATEGORY_SWRESAMPLER: i32 = 10;
/// `AV_CLASS_CATEGORY_HWDEVICE`.
pub const AV_CLASS_CATEGORY_HWDEVICE: i32 = 11;
/// `AV_CLASS_CATEGORY_DEVICE_VIDEO_OUTPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_VIDEO_OUTPUT: i32 = 40;
/// `AV_CLASS_CATEGORY_DEVICE_VIDEO_INPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_VIDEO_INPUT: i32 = 41;
/// `AV_CLASS_CATEGORY_DEVICE_AUDIO_OUTPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_AUDIO_OUTPUT: i32 = 42;
/// `AV_CLASS_CATEGORY_DEVICE_AUDIO_INPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_AUDIO_INPUT: i32 = 43;
/// `AV_CLASS_CATEGORY_DEVICE_OUTPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_OUTPUT: i32 = 44;
/// `AV_CLASS_CATEGORY_DEVICE_INPUT`.
pub const AV_CLASS_CATEGORY_DEVICE_INPUT: i32 = 45;
/// `AV_CLASS_CATEGORY_NB`.
pub const AV_CLASS_CATEGORY_NB: i32 = 46;

/// `AV_CLASS_STATE_INITIALIZED`.
pub const AV_CLASS_STATE_INITIALIZED: u32 = 1;

/// `AV_IS_INPUT_DEVICE()`.
#[must_use]
pub const fn av_is_input_device(category: i32) -> bool {
    category == AV_CLASS_CATEGORY_DEVICE_VIDEO_INPUT
        || category == AV_CLASS_CATEGORY_DEVICE_AUDIO_INPUT
        || category == AV_CLASS_CATEGORY_DEVICE_INPUT
}

/// `AV_IS_OUTPUT_DEVICE()`.
#[must_use]
pub const fn av_is_output_device(category: i32) -> bool {
    category == AV_CLASS_CATEGORY_DEVICE_VIDEO_OUTPUT
        || category == AV_CLASS_CATEGORY_DEVICE_AUDIO_OUTPUT
        || category == AV_CLASS_CATEGORY_DEVICE_OUTPUT
}

/// `AV_LOG_C()`: add a color number to a log level.
#[must_use]
pub const fn av_log_c(value: i32) -> i32 {
    value << 8
}

/// The safe counterpart of the `AVClass` fields that logging uses.
///
/// C obtains these fields from an `AVClass` pointer stored in the object. The
/// port stores the data directly, so a context has no pointer or lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogContext {
    /// The `AVClass.class_name` value.
    pub name: &'static str,
    /// The `AVClass.category` value.
    pub category: i32,
    /// The parent context shown before this one, if any.
    pub parent: Option<&'static LogContext>,
    /// The `AVClass.log_level_offset_offset` target, copied into the context.
    pub level_offset: i32,
}

impl LogContext {
    /// A context with no parent and a zero level offset.
    #[must_use]
    pub const fn new(name: &'static str, category: i32) -> Self {
        Self {
            name,
            category,
            parent: None,
            level_offset: 0,
        }
    }

    /// A context with a parent.
    #[must_use]
    pub const fn with_parent(
        name: &'static str,
        category: i32,
        parent: &'static LogContext,
    ) -> Self {
        Self {
            name,
            category,
            parent: Some(parent),
            level_offset: 0,
        }
    }

    /// A context with a log-level offset.
    #[must_use]
    pub const fn with_level_offset(mut self, offset: i32) -> Self {
        self.level_offset = offset;
        self
    }
}

/// `av_default_item_name()`.
#[must_use]
pub fn av_default_item_name(context: &LogContext) -> &'static str {
    context.name
}

/// `av_default_get_category()`.
#[must_use]
pub fn av_default_get_category(context: &LogContext) -> i32 {
    context.category
}

/// A logging callback. C passes a `va_list`; the port passes the formatted
/// message as a string.
pub type LogCallback = dyn Fn(Option<LogContext>, i32, &str) + Send + Sync;

static LEVEL: AtomicI32 = AtomicI32::new(AV_LOG_INFO);
static FLAGS: AtomicI32 = AtomicI32::new(0);

fn callback_store() -> &'static Mutex<Option<Arc<LogCallback>>> {
    static CALLBACK: OnceLock<Mutex<Option<Arc<LogCallback>>>> = OnceLock::new();
    CALLBACK.get_or_init(|| {
        let default: Arc<LogCallback> = Arc::new(av_log_default_callback);
        Mutex::new(Some(default))
    })
}

fn lock_callback() -> std::sync::MutexGuard<'static, Option<Arc<LogCallback>>> {
    callback_store()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn level_name(level: i32) -> &'static str {
    match level {
        AV_LOG_QUIET => "quiet",
        AV_LOG_PANIC => "panic",
        AV_LOG_FATAL => "fatal",
        AV_LOG_ERROR => "error",
        AV_LOG_WARNING => "warning",
        AV_LOG_INFO => "info",
        AV_LOG_VERBOSE => "verbose",
        AV_LOG_DEBUG => "debug",
        AV_LOG_TRACE => "trace",
        _ => "",
    }
}

fn sanitize(text: &str) -> String {
    text.chars()
        .map(|character| {
            let value = character as u32;
            if value < 0x08 || (0x0D < value && value < 0x20) {
                '?'
            } else {
                character
            }
        })
        .collect()
}

fn write_snprintf(line: &mut [u8], text: &str) -> usize {
    let length = text.len();
    let size = line.len();
    if size > 0 {
        let written = length.min(size - 1);
        line[..written].copy_from_slice(&text.as_bytes()[..written]);
        line[written] = 0;
    }
    length
}

fn format_line(
    context: Option<LogContext>,
    level: i32,
    message: &str,
    print_prefix: &mut bool,
) -> String {
    let mut output = String::new();

    if *print_prefix {
        if let Some(context) = context {
            if let Some(parent) = context.parent {
                output.push_str(&format!("[{}] ", parent.name));
            }
            output.push_str(&format!("[{}] ", context.name));
        }
        if level > AV_LOG_QUIET && FLAGS.load(Ordering::Relaxed) & AV_LOG_PRINT_LEVEL != 0 {
            output.push_str(&format!("[{}] ", level_name(level)));
        }
    }

    output.push_str(message);
    if !output.is_empty() {
        *print_prefix = message
            .as_bytes()
            .last()
            .is_some_and(|byte| matches!(byte, b'\n' | b'\r'));
    }
    output
}

fn format_time_prefix(level: i32, print_prefix: bool) -> String {
    let flags = FLAGS.load(Ordering::Relaxed);
    if !print_prefix
        || level <= AV_LOG_QUIET
        || flags & (AV_LOG_PRINT_TIME | AV_LOG_PRINT_DATETIME) == 0
    {
        return String::new();
    }
    format_date_now(flags & AV_LOG_PRINT_DATETIME != 0)
}

#[cfg(windows)]
fn format_date_now(include_date: bool) -> String {
    use crate::bprint::{
        AV_BPRINT_SIZE_UNLIMITED, av_bprint_finalize, av_bprint_init, av_bprint_strftime,
        av_bprintf,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_micros() as i64);
    let Some(tm) = crate::parseutils::localtime(micros / 1_000_000) else {
        return String::new();
    };
    let mut buffer = av_bprint_init(0, AV_BPRINT_SIZE_UNLIMITED);
    if include_date {
        av_bprint_strftime(&mut buffer, b"%Y-%m-%d ", &tm);
    }
    av_bprint_strftime(&mut buffer, b"%H:%M:%S", &tm);
    av_bprintf(&mut buffer, format_args!(".{:03} ", (micros / 1000) % 1000));
    String::from_utf8_lossy(&av_bprint_finalize(&mut buffer)).into_owned()
}

#[cfg(not(windows))]
fn format_date_now(_include_date: bool) -> String {
    String::new()
}

struct RepeatState {
    print_prefix: bool,
    count: u32,
    previous: String,
}

fn repeat_store() -> &'static Mutex<RepeatState> {
    static REPEAT: OnceLock<Mutex<RepeatState>> = OnceLock::new();
    REPEAT.get_or_init(|| {
        Mutex::new(RepeatState {
            print_prefix: true,
            count: 0,
            previous: String::new(),
        })
    })
}

/// `av_log_default_callback()`: write one line to stderr.
///
/// ANSI and Windows console colors are not emitted. The repeated-message count
/// is printed without the interim terminal-only line.
pub fn av_log_default_callback(context: Option<LogContext>, level: i32, message: &str) {
    let level = if level >= 0 { level & 0xFF } else { level };
    if level > av_log_get_level() {
        return;
    }

    let mut state = repeat_store()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let print_prefix = state.print_prefix;
    let line = format_line(context, level, message, &mut state.print_prefix);
    let time = format_time_prefix(level, print_prefix);

    if FLAGS.load(Ordering::Relaxed) & AV_LOG_SKIP_REPEATED != 0
        && state.print_prefix
        && !line.is_empty()
        && line == state.previous
        && !line.ends_with('\r')
    {
        state.count += 1;
        return;
    }
    if state.count > 0 {
        eprintln!("    Last message repeated {} times", state.count);
        state.count = 0;
    }
    let text = sanitize(&line);
    state.previous = line;
    eprint!("{time}{text}");
}

/// `av_log_format_line2()`: format a line into `line`.
///
/// Returns the full length, even when the buffer is too small. An empty buffer
/// performs no write, like `line_size == 0` in the original.
pub fn av_log_format_line2(
    context: Option<LogContext>,
    level: i32,
    args: Arguments<'_>,
    line: &mut [u8],
    print_prefix: &mut bool,
) -> usize {
    let message = format!("{args}");
    let text = format_line(context, level, &message, print_prefix);
    write_snprintf(line, &text)
}

/// `av_log_format_line()`: the wrapper that discards the return value.
pub fn av_log_format_line(
    context: Option<LogContext>,
    level: i32,
    args: Arguments<'_>,
    line: &mut [u8],
    print_prefix: &mut bool,
) {
    av_log_format_line2(context, level, args, line, print_prefix);
}

/// `av_vlog()`: the `va_list` form collapses to [`av_log`] in Rust.
pub fn av_vlog(context: Option<LogContext>, level: i32, args: Arguments<'_>) {
    av_log(context, level, args);
}

/// `av_log()`: format and send a message to the current callback.
pub fn av_log(context: Option<LogContext>, level: i32, args: Arguments<'_>) {
    let mut level = level;
    if let Some(context) = context
        && level >= AV_LOG_FATAL
        && context.level_offset != 0
    {
        level += context.level_offset;
    }
    let message = format!("{args}");
    let callback = lock_callback().clone();
    if let Some(callback) = callback {
        callback(context, level, &message);
    }
}

/// `av_log_once()`: use one level for the first call and another after that.
pub fn av_log_once(
    context: Option<LogContext>,
    initial_level: i32,
    subsequent_level: i32,
    state: &mut bool,
    args: Arguments<'_>,
) {
    av_log(
        context,
        if *state {
            subsequent_level
        } else {
            initial_level
        },
        args,
    );
    *state = true;
}

/// `av_log_get_level()`.
#[must_use]
pub fn av_log_get_level() -> i32 {
    LEVEL.load(Ordering::Relaxed)
}

/// `av_log_set_level()`.
pub fn av_log_set_level(level: i32) {
    LEVEL.store(level, Ordering::Relaxed);
}

/// `av_log_set_flags()`.
pub fn av_log_set_flags(flags: i32) {
    FLAGS.store(flags, Ordering::Relaxed);
}

/// `av_log_get_flags()`.
#[must_use]
pub fn av_log_get_flags() -> i32 {
    FLAGS.load(Ordering::Relaxed)
}

/// `av_log_set_callback()`. `None` disables logging, like a NULL C callback.
pub fn av_log_set_callback(callback: Option<Arc<LogCallback>>) {
    *lock_callback() = callback;
}

fn missing_feature_sample(sample: bool, context: Option<LogContext>, message: &str) {
    av_log(context, AV_LOG_WARNING, format_args!("{message}"));
    av_log(
        context,
        AV_LOG_WARNING,
        format_args!(
            " is not implemented. Update your FFmpeg version to the newest one from Git. \
             If the problem still occurs, it means that your file has a feature which has not \
             been implemented.\n"
        ),
    );
    if sample {
        av_log(
            context,
            AV_LOG_WARNING,
            format_args!(
                "If you want to help, upload a sample of this file to \
                 https://streams.videolan.org/upload/ and contact the ffmpeg-devel mailing \
                 list. (ffmpeg-devel@ffmpeg.org)\n"
            ),
        );
    }
}

/// `avpriv_request_sample()`.
pub fn avpriv_request_sample(context: Option<LogContext>, message: &str) {
    missing_feature_sample(true, context, message);
}

/// `avpriv_report_missing_feature()`.
pub fn avpriv_report_missing_feature(context: Option<LogContext>, message: &str) {
    missing_feature_sample(false, context, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn reset() {
        av_log_set_level(AV_LOG_INFO);
        av_log_set_flags(0);
        let default: Arc<LogCallback> = Arc::new(av_log_default_callback);
        av_log_set_callback(Some(default));
    }

    #[test]
    fn constants_and_categories_match_the_header() {
        assert_eq!(
            (
                AV_LOG_QUIET,
                AV_LOG_PANIC,
                AV_LOG_FATAL,
                AV_LOG_ERROR,
                AV_LOG_WARNING,
                AV_LOG_INFO,
                AV_LOG_VERBOSE,
                AV_LOG_DEBUG,
                AV_LOG_TRACE,
            ),
            (-8, 0, 8, 16, 24, 32, 40, 48, 56)
        );
        assert_eq!(AV_LOG_MAX_OFFSET, 64);
        assert_eq!(av_log_c(5), 1280);
        assert_eq!(AV_CLASS_CATEGORY_NB, 46);
        assert_eq!(AV_CLASS_STATE_INITIALIZED, 1);
        assert!(av_is_input_device(AV_CLASS_CATEGORY_DEVICE_INPUT));
        assert!(av_is_output_device(AV_CLASS_CATEGORY_DEVICE_OUTPUT));
        assert!(!av_is_input_device(AV_CLASS_CATEGORY_INPUT));
    }

    #[test]
    fn format_line_handles_prefix_levels_and_truncation() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reset();

        let mut line = [0xAA; 32];
        let mut prefix = true;
        assert_eq!(
            av_log_format_line2(
                None,
                AV_LOG_INFO,
                format_args!("hello\n"),
                &mut line,
                &mut prefix
            ),
            6
        );
        assert_eq!(&line[..7], b"hello\n\0");
        assert!(prefix);

        let mut line = [0xAA; 5];
        let mut prefix = true;
        assert_eq!(
            av_log_format_line2(
                None,
                AV_LOG_INFO,
                format_args!("hello\n"),
                &mut line,
                &mut prefix
            ),
            6
        );
        assert_eq!(&line, b"hell\0");

        av_log_set_flags(AV_LOG_PRINT_LEVEL);
        let mut line = [0xAA; 32];
        let mut prefix = true;
        assert_eq!(
            av_log_format_line2(
                None,
                AV_LOG_WARNING,
                format_args!("hot\n"),
                &mut line,
                &mut prefix
            ),
            14
        );
        assert_eq!(&line[..15], b"[warning] hot\n\0");

        av_log_set_flags(0);
        let mut empty = [];
        let mut prefix = true;
        assert_eq!(
            av_log_format_line2(
                None,
                AV_LOG_INFO,
                format_args!("hello\n"),
                &mut empty,
                &mut prefix
            ),
            6
        );
        assert!(prefix);

        let context = LogContext::new("Ctx", AV_CLASS_CATEGORY_DECODER);
        let mut line = [0xAA; 32];
        let mut prefix = true;
        av_log_format_line(
            Some(context),
            AV_LOG_INFO,
            format_args!("x"),
            &mut line,
            &mut prefix,
        );
        assert_eq!(&line[..8], b"[Ctx] x\0");
        assert!(!prefix);

        static PARENT: LogContext = LogContext::new("Parent", AV_CLASS_CATEGORY_INPUT);
        let mut line = [0xAA; 32];
        let mut prefix = true;
        av_log_format_line(
            Some(LogContext::with_parent(
                "Child",
                AV_CLASS_CATEGORY_DECODER,
                &PARENT,
            )),
            AV_LOG_INFO,
            format_args!("x"),
            &mut line,
            &mut prefix,
        );
        assert_eq!(&line[..19], b"[Parent] [Child] x\0");
        assert!(!prefix);
    }

    #[test]
    fn callback_levels_offsets_and_once_match_the_original() {
        type LogEvents = Arc<Mutex<Vec<(Option<&'static str>, i32, String)>>>;

        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reset();

        let events: LogEvents = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        av_log_set_callback(Some(Arc::new(move |context, level, message| {
            sink.lock().unwrap().push((
                context.map(|context| context.name),
                level,
                message.to_owned(),
            ));
        })));
        av_log_set_level(AV_LOG_DEBUG);

        let context = LogContext::new("Codec", AV_CLASS_CATEGORY_DECODER).with_level_offset(8);
        av_log(Some(context), AV_LOG_ERROR, format_args!("bad {}", 7));
        av_log(None, AV_LOG_DEBUG, format_args!("debug"));

        let mut once = false;
        av_log_once(
            None,
            AV_LOG_WARNING,
            AV_LOG_DEBUG,
            &mut once,
            format_args!("once"),
        );
        av_log_once(
            None,
            AV_LOG_WARNING,
            AV_LOG_DEBUG,
            &mut once,
            format_args!("once"),
        );

        let events = events.lock().unwrap();
        assert_eq!(
            events.as_slice(),
            &[
                (Some("Codec"), 24, "bad 7".to_owned()),
                (None, 48, "debug".to_owned()),
                (None, 24, "once".to_owned()),
                (None, 48, "once".to_owned()),
            ]
        );
        reset();
    }

    #[test]
    fn default_context_helpers_use_the_context_fields() {
        let context = LogContext::new("Muxer", AV_CLASS_CATEGORY_MUXER);
        assert_eq!(av_default_item_name(&context), "Muxer");
        assert_eq!(av_default_get_category(&context), AV_CLASS_CATEGORY_MUXER);
    }
}
