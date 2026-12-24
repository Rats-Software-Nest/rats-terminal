//! Coletor mínimo: uma linha por evento ou span, campos separados por `|`.

use std::{
    fmt::{Debug, Write as _},
    fs::File,
    io::Write,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use tracing::{
    Event, Metadata, Subscriber,
    field::{Field, Visit},
    span,
};

pub(super) fn install(file: File) {
    let collector = Collector {
        file: Mutex::new(file),
        spans: AtomicU64::new(1),
    };
    tracing::subscriber::set_global_default(collector).unwrap();
}

struct Collector {
    file: Mutex<File>,
    spans: AtomicU64,
}

struct Line(String);

impl Visit for Line {
    fn record_str(&mut self, field: &Field, value: &str) {
        write!(self.0, "|{field}={value}").unwrap();
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        write!(self.0, "|{field}={value:?}").unwrap();
    }
}

impl Collector {
    fn write(&self, line: Line) {
        writeln!(self.file.lock().unwrap(), "{}", line.0).unwrap();
    }
}

impl Subscriber for Collector {
    // Aceita todos os níveis e targets, inclusive TRACE.
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, attributes: &span::Attributes<'_>) -> span::Id {
        let metadata = attributes.metadata();
        let mut line = Line(format!("SPAN|{}|{}", metadata.target(), metadata.name()));
        attributes.record(&mut line);
        self.write(line);
        span::Id::from_u64(self.spans.fetch_add(1, Ordering::Relaxed))
    }

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        let mut line = Line(format!("{}|{}", metadata.level(), metadata.target()));
        event.record(&mut line);
        self.write(line);
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}
