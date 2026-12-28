// 电脑系统音频实时推流（WASAPI Loopback 32kHz 16-bit 单声道 PCM → 零延迟 mpsc 推送给手机端）
// 仅在有手机客户端连接 /api/mobile/audio/stream 时启动采集，断开后自动停止释放资源。

use axum::body::Bytes;
use futures_core::Stream;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};
use tokio::sync::mpsc;

pub const STREAM_SAMPLE_RATE: u32 = 32_000;
/// 每帧 20ms（640 samples * 2 bytes = 1280 bytes），兼顾低延迟与网络包效率
const FRAME_BYTES: usize = 1280;
/// 每个客户端最多缓冲 6 帧（~120ms），慢客户端自动丢帧，绝不积压延迟
const CLIENT_QUEUE_CAP: usize = 6;

pub struct AudioStreamHub {
    clients: Mutex<Vec<mpsc::Sender<Bytes>>>,
    running: Arc<AtomicBool>,
}

impl AudioStreamHub {
    pub fn global() -> &'static AudioStreamHub {
        static HUB: OnceLock<AudioStreamHub> = OnceLock::new();
        HUB.get_or_init(|| AudioStreamHub {
            clients: Mutex::new(Vec::new()),
            running: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn subscribe(&self) -> Result<AudioRxStream, String> {
        #[cfg(not(feature = "screen-capture"))]
        {
            return Err("当前构建未启用音频采集功能".to_string());
        }
        #[cfg(feature = "screen-capture")]
        {
            let (tx, rx) = mpsc::channel(CLIENT_QUEUE_CAP);
            {
                let mut clients = self.clients.lock().unwrap();
                clients.push(tx);
            }
            self.ensure_capture_thread();
            Ok(AudioRxStream { rx })
        }
    }

    fn has_clients(&self) -> bool {
        !self.clients.lock().unwrap().is_empty()
    }

    fn broadcast(&self, frame: Bytes) {
        let mut clients = self.clients.lock().unwrap();
        clients.retain(|tx| match tx.try_send(frame.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => true, // 丢弃旧帧防延迟雪球
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    #[cfg(feature = "screen-capture")]
    fn ensure_capture_thread(&self) {
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let running = self.running.clone();
        std::thread::Builder::new()
            .name("mobile-audio-stream".to_string())
            .spawn(move || {
                if let Err(e) = loopback_stream_loop(&running) {
                    log::warn!("[AudioStream] 停止: {e}");
                }
                running.store(false, Ordering::SeqCst);
            })
            .ok();
    }
}

pub struct AudioRxStream {
    rx: mpsc::Receiver<Bytes>,
}

impl Stream for AudioRxStream {
    type Item = Result<Bytes, std::io::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx).map(|opt| opt.map(Ok))
    }
}

#[cfg(feature = "screen-capture")]
fn loopback_stream_loop(running: &AtomicBool) -> Result<(), String> {
    use std::collections::VecDeque;
    use wasapi::{initialize_mta, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

    let _ = initialize_mta();
    let enumerator = DeviceEnumerator::new().map_err(|e| format!("音频枚举失败: {e}"))?;
    let device = enumerator
        .get_default_device(&Direction::Render)
        .map_err(|e| format!("默认扬声器打开失败: {e}"))?;
    let mut client = device
        .get_iaudioclient()
        .map_err(|e| format!("AudioClient 获取失败: {e}"))?;

    let format = WaveFormat::new(
        16,
        16,
        &SampleType::Int,
        STREAM_SAMPLE_RATE as usize,
        1,
        None,
    );
    let (default_period, min_period) = client
        .get_device_period()
        .map_err(|e| format!("取设备周期失败: {e}"))?;
    let period = if min_period > 0 { min_period } else { default_period };
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: period,
    };
    client
        .initialize_client(&format, &Direction::Capture, &mode)
        .map_err(|e| format!("音频流初始化失败: {e}"))?;

    let h_event = client
        .set_get_eventhandle()
        .map_err(|e| format!("事件句柄创建失败: {e}"))?;
    let capture = client
        .get_audiocaptureclient()
        .map_err(|e| format!("采集客户端获取失败: {e}"))?;

    client
        .start_stream()
        .map_err(|e| format!("音频流启动失败: {e}"))?;

    let mut queue: VecDeque<u8> = VecDeque::with_capacity(FRAME_BYTES * 8);
    let hub = AudioStreamHub::global();

    while hub.has_clients() && running.load(Ordering::SeqCst) {
        let _ = capture.read_from_device_to_deque(&mut queue);
        while queue.len() >= FRAME_BYTES {
            let frame: Vec<u8> = queue.drain(..FRAME_BYTES).collect();
            hub.broadcast(Bytes::from(frame));
        }
        let _ = h_event.wait_for_event(30);
    }

    let _ = client.stop_stream();
    Ok(())
}
