// 电脑系统音频实时推流（WASAPI Loopback 48kHz 16-bit 单声道 PCM → IMA ADPCM 4:1 压缩推流）
// 仅在有手机客户端连接 /api/mobile/audio/stream 时启动采集，断开后自动停止释放资源。

use axum::body::Bytes;
use futures_core::Stream;
use std::pin::Pin;
#[cfg(feature = "screen-capture")]
use std::sync::atomic::Ordering;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};
use tokio::sync::mpsc;

#[cfg(feature = "screen-capture")]
pub const STREAM_SAMPLE_RATE: u32 = 48_000;
/// 每帧 10ms = 480 样本（960 字节 PCM → 244 字节 IMA ADPCM，原生 48kHz 音质，带宽 24KB/s）
#[cfg(feature = "screen-capture")]
const FRAME_SAMPLES: usize = 480;
#[cfg(feature = "screen-capture")]
const FRAME_PCM_BYTES: usize = FRAME_SAMPLES * 2;
/// 每个客户端最多缓冲 8 帧（~80ms），严控服务端排队延迟
#[cfg(feature = "screen-capture")]
const CLIENT_QUEUE_CAP: usize = 8;

#[cfg(feature = "screen-capture")]
const IMA_INDEX_TABLE: [i32; 16] = [
    -1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8,
];

#[cfg(feature = "screen-capture")]
const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// 将 480 样本（960 字节小端 i16 PCM）压缩为 244 字节自包含 IMA ADPCM 包
#[cfg(feature = "screen-capture")]
fn encode_adpcm_frame(pcm: &[u8], step_index: &mut i32) -> Bytes {
    let mut out = Vec::with_capacity(4 + (FRAME_SAMPLES - 1).div_ceil(2));
    let s0 = i16::from_le_bytes([pcm[0], pcm[1]]);
    let mut predictor = s0 as i32;
    let init_idx = (*step_index).clamp(0, 88);

    out.extend_from_slice(&s0.to_le_bytes());
    out.push(init_idx as u8);
    out.push(0);

    let mut cur_byte: u8 = 0;
    for i in 1..FRAME_SAMPLES {
        let sample = i16::from_le_bytes([pcm[i * 2], pcm[i * 2 + 1]]) as i32;
        let step = IMA_STEP_TABLE[*step_index as usize];
        let mut diff = sample - predictor;
        let mut code: u8 = 0;
        if diff < 0 {
            code = 8;
            diff = -diff;
        }
        let mut temp_step = step;
        if diff >= temp_step {
            code |= 4;
            diff -= temp_step;
        }
        temp_step >>= 1;
        if diff >= temp_step {
            code |= 2;
            diff -= temp_step;
        }
        temp_step >>= 1;
        if diff >= temp_step {
            code |= 1;
        }

        let mut delta = step >> 3;
        if (code & 4) != 0 {
            delta += step;
        }
        if (code & 2) != 0 {
            delta += step >> 1;
        }
        if (code & 1) != 0 {
            delta += step >> 2;
        }
        if (code & 8) != 0 {
            predictor -= delta;
        } else {
            predictor += delta;
        }
        predictor = predictor.clamp(-32768, 32767);
        *step_index = (*step_index + IMA_INDEX_TABLE[(code & 0x0f) as usize]).clamp(0, 88);

        if (i - 1) % 2 == 0 {
            cur_byte = code & 0x0f;
        } else {
            cur_byte |= (code & 0x0f) << 4;
            out.push(cur_byte);
        }
    }
    if (FRAME_SAMPLES - 1) % 2 != 0 {
        out.push(cur_byte);
    }
    Bytes::from(out)
}

#[allow(dead_code)]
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

    #[cfg(feature = "screen-capture")]
    fn has_clients(&self) -> bool {
        !self.clients.lock().unwrap().is_empty()
    }

    #[cfg(feature = "screen-capture")]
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
                let hub = AudioStreamHub::global();
                while hub.has_clients() && running.load(Ordering::SeqCst) {
                    if let Err(e) = loopback_stream_loop(&running) {
                        log::warn!("[AudioStream] 采集异常，准备重连默认设备: {e}");
                        std::thread::sleep(std::time::Duration::from_millis(800));
                    } else {
                        break;
                    }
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

    let mut queue: VecDeque<u8> = VecDeque::with_capacity(FRAME_PCM_BYTES * 8);
    let hub = AudioStreamHub::global();
    let silence_pcm = vec![0u8; FRAME_PCM_BYTES];
    let mut zero_idx = 0i32;
    let silence_packet = encode_adpcm_frame(&silence_pcm, &mut zero_idx);
    let mut step_index = 0i32;
    let mut last_send = std::time::Instant::now();

    while hub.has_clients() && running.load(Ordering::SeqCst) {
        let _ = capture.read_from_device_to_deque(&mut queue);
        if queue.len() >= FRAME_PCM_BYTES {
            while queue.len() >= FRAME_PCM_BYTES {
                let frame: Vec<u8> = queue.drain(..FRAME_PCM_BYTES).collect();
                let encoded = encode_adpcm_frame(&frame, &mut step_index);
                hub.broadcast(encoded);
            }
            last_send = std::time::Instant::now();
        } else if queue.is_empty() && last_send.elapsed() >= std::time::Duration::from_millis(1000) {
            // 仅在完全静音且超过 1 秒无音频数据时发保活静音包，避免打断正常音频连续性
            hub.broadcast(silence_packet.clone());
            last_send = std::time::Instant::now();
        }
        let _ = h_event.wait_for_event(10);
    }

    let _ = client.stop_stream();
    Ok(())
}
