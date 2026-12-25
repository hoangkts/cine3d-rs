# Đề xuất tích hợp Sculta và Jolteon vào Cine3D trên Linux

**Phạm vi.** Giữ đường kết xuất SDF của Rust làm mặc định. Thử một cú máy có mô hình tĩnh do Sculta tạo, dùng Jolteon trên CPU để dựng ảnh và FFmpeg để ghép phim. Chỉ mở rộng sang nhân vật sau khi kiểm chứng biến dạng da và biểu cảm.

## 1. Bằng chứng và giới hạn

Đã chạy thử **ngoài Cine3D** trên Linux x86-64, giới hạn hai CPU logic Xeon Platinum 8573C. Chưa tích hợp vào MCP, chưa đo trên VPS sản xuất.

| Phép thử | Kết quả và quyết định |
|---|---|
| [Sculta 0.4.7](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.7) → GLB → [Jolteon 211fdc43](https://github.com/wrong-nebula/jolteon/tree/211fdc43be42782a6597f5432a77b14f6e5b5b29) | Sa bàn giữ 22 bộ phận. Đế 94 × 78 × 3 mm trở thành 0,094 × 0,003 × 0,078 m, trục Y hướng lên. Chuẩn hóa đơn vị và trục đúng một lần. |
| Máy quay di chuyển | MP4 H.264 không tiếng, 24 khung ở 480 × 270 trong 1 giây. Trung vị ba lần dựng cùng góc tĩnh theo nhật ký Jolteon là 105,3 ms ở `fast` và 352,6 ms ở `pt` với 4 mẫu mỗi điểm ảnh. Bóng còn nhiễu. Đo lại cả thời gian chờ, nạp, ghi và mã hóa trước khi ước tính chi phí phim dài. |
| Khóa chuyển động nâng mái 20 mm ở giây 0 | `jolteon render` cho hình trùng tư thế nghỉ. Khi tính vị trí bên ngoài rồi gửi năm tư thế 20, 15, 10, 5, 0 mm với máy cố định, cả năm hình khác nhau và hai đầu khớp ảnh đối chứng. Chỉ phép tịnh tiến vật cứng đã đạt. |
| Nhập rồi xuất GLB qua Sculta WASM 0.4.7 | Một lưới được giữ, một clip bị mất. Giữ riêng dữ liệu gốc có xương, trọng số, biểu cảm và clip. Xem [giới hạn định dạng](https://github.com/wrong-nebula/sculta/blob/bdf85539a2b458ba50e2acd92ec8a15d3bbc048b/docs/reference/language-and-formats.md#L191-L211) ở bản nguồn đối chiếu. |

## 2. Các thay đổi đề xuất theo thứ tự

| Đợt | Điểm ghép | Công việc và điều kiện nghiệm thu |
|---|---|---|
| A · Tách bộ dựng | [pipeline.rs](../crates/cine3d-engine/src/pipeline.rs), [sdf.rs](../crates/cine3d-engine/src/sdf.rs) | Tách đoạn gọi `render_scene_frame` ở `render_frame_png`, `render_shot_preview` và `render_project_final_with_job`. Cho cả ba dùng cùng `FrameContext` và `FrameRenderer`. Bọc SDF trước. So ảnh PNG tại cùng khung, độ phân giải và seed trên hai dự án trong `examples/` trước và sau khi tách. |
| B · Dữ liệu | [cine3d-schema](../crates/cine3d-schema/src/lib.rs) | Thêm `FilmSpecV2` tự chứa gồm cut, scenes, score, tài sản Sculta nội tuyến và lựa chọn bộ dựng theo ID cú máy. Chuyển cả tệp mới lẫn bộ JSON cũ sang cùng `ProjectSpec` và bảng tài sản. Kiểm tra phiên bản, liên kết, dung lượng, giới hạn khung và tính năng được hỗ trợ trước khi nhận việc. |
| C · CPU | [cine3d-cli](../crates/cine3d-cli/src/main.rs), [cine3d-engine](../crates/cine3d-engine/src/lib.rs) | `GeometryBuilder` xuất GLB một lần cho từng nội dung và bản build. `PoseSampler` trả tư thế tại thời điểm yêu cầu. `FrameRenderer` gọi Jolteon với `--backend cpu`. Lúc đầu chỉ nhận cú dùng toàn bộ lưới tĩnh, chưa trộn SDF và lưới trong một cú. |
| D · Điều phối | [cine3d-mcp](../crates/cine3d-mcp/src/main.rs) | Đặt cờ bật thử theo dự án. Giữ `start_render_job` gọi CLI nền và `get_render_job_status` đọc trạng thái. Bổ sung giới hạn đồng thời, phiên bản đầu vào, hủy và tiếp tục. Thử dừng giữa chừng, chạy lại, cập nhật dự án khi đang dựng và hai lần hoàn tất trái thứ tự. |
| E · Nhân vật | `PoseSampler` và bộ nạp GLB mới | Thử ba khớp và một kênh biểu cảm. Dùng máy cố định, đánh dấu vị trí đầu đuôi, ngón chân chịu lực và mí mắt ở ít nhất ba mốc. Đối chiếu clip 30 fps được lấy mẫu theo giây vào phim 24 fps. Chỉ công bố khả năng đã vượt kiểm thử. |

**Thời gian và màu.** `FrameContext` chứa số khung cục bộ, số khung toàn phim, fps, kích thước và seed. Dùng `f / fps` cho thời gian clip, `global_frame / fps` cho âm thanh, giữ `f / (n - 1)` cho Rhai với n > 1 và 0 nếu n = 1. Phân biệt đầu ra RGB tuyến tính của SDF với PNG đã xử lý màu của Jolteon. Chỉ truyền ảnh tuyến tính vào [hậu kỳ Cine3D](../crates/cine3d-engine/src/grade.rs). Kiểm thử riêng fade, độ sáng và hạt phim trước khi mở bản cuối.

**Lưới và xương.** Thử [Hullyeah](https://github.com/wrong-nebula/hullyeah/tree/da43dee73d5c20b9f2c15b2b71158d02223973be) trước khi gắn xương. Giữ tọa độ, pháp tuyến, UV và tiếp tuyến dạng float32 cho [bộ nạp Jolteon](https://github.com/wrong-nebula/jolteon/blob/211fdc43be42782a6597f5432a77b14f6e5b5b29/crates/jolteon-cpu/src/loaders.rs#L874-L912). Kiểm tra cách [BoneDry nhập hoạt ảnh](https://github.com/wrong-nebula/bonedry/blob/d9e347466d24891163e0ead9c23fe6a5d262b4a3/crates/bonedry-export/src/glb_import.rs#L650-L775) trước khi dùng lại dữ liệu. Áp morph rồi biến dạng theo xương, cập nhật pháp tuyến và gửi tư thế tĩnh từng khung. Chưa kiểm chứng BoneDry và Hullyeah bằng bản native.

## 3. Hợp đồng MCP tương thích ngược

- Giữ nguyên 13 công cụ, đối số bắt buộc, tên trường trả về và đường đi v1 khi cờ tắt. Bổ sung kiểm thử `tools/list` ở cả hai chế độ. Chỉ khi bật v2 mới quảng bá `get_engine_capabilities` và `cancel_render_job`. Kiểm tra phiên bản cả MCP và CLI trước khi chọn backend mới.
- Đề xuất `write_project_files` nhận `film_json` kèm `expected_revision`, loại trừ đồng thời `cut_json`, `scene_json` và `score_json` trong cùng yêu cầu. Lưu ở phiên bản bất biến, giữ dữ liệu cũ. Cho `read_project_files` và `validate_project` đọc rõ phiên bản. Xử lý thiếu engine bằng lỗi có `shot_id`, tên tính năng và cách khắc phục. Tránh tự đổi bộ dựng giữa cú.
- Cho phép `render_frame`, `render_shot_preview` và `start_render_job` nhận `revision`, `profile` và `seed` tùy chọn. Trả thêm `revision`, `worker_build`, `stage` và `warnings` ở v2. Dùng cùng tham số cho CLI. Hiện tại `scaffold_short_film` có trần 12 cú ở cả schema MCP và [presets.rs](../crates/cine3d-engine/src/presets.rs). Thử nhập trực tiếp danh sách 24 cú qua v2.
- Một job dùng một thư mục riêng. Lấy khóa chống trùng từ chủ dự án, revision, cấu hình dựng và phiên bản công cụ. Lưu số khung đã kiểm tra theo đoạn. Trước công bố, kiểm tra quyền, revision và phiên nhận việc còn hiệu lực. Đổi tên nguyên tử trên cùng hệ thống tệp. Hủy lặp an toàn, giữ bản đã duyệt.

## 4. Kiểm tra nhanh trên Linux

Dùng binary từ hai phiên bản đã nêu, FFmpeg có libx264, ffprobe và Bash. Chạy trong môi trường kiểm thử không cấp GPU. Mẫu tối giản sau dùng hai khối để phát hiện lỗi mất đối tượng, khác sa bàn 22 bộ phận dùng để đo.

```bash
set -euo pipefail
work=$(mktemp -d)
cd "$work"
cat > stage.sculta <<'MODEL'
units("mm")
base = box(100,70,4,at=(0,0,2)) | color(0.68,0.42,0.21)
roof = box(70,40,3,at=(0,0,38)) | color(0.77,0.15,0.06)
MODEL
sculta eval --strict --scene --out stage.glb stage.sculta
jolteon inspect stage.glb > inspect.log 2>&1
grep -F 'objs(2)' inspect.log
for i in {0..23}
do
  jolteon render stage.glb --strict --backend cpu --mode fast --res 480x270 \
    --az "$((17+i))" --el 22 --fill 0.95 --env studio_soft \
    --out "f$i.png" > "f$i.log" 2>&1
  grep -qF 'cpu:fast' "f$i.log"
  grep -qF 'strict=PASS' "f$i.log"
done
if cmp -s f0.png f23.png
then
  exit 1
fi
ffmpeg -v error -nostdin -n -framerate 24 -start_number 0 -i 'f%d.png' \
  -frames:v 24 -an -c:v libx264 -pix_fmt yuv420p -movflags +faststart test.mp4
frames=$(ffprobe -v error -select_streams v:0 -count_frames \
  -show_entries stream=nb_read_frames -of csv=p=0 test.mp4)
test "$frames" = 24
echo "$work/test.mp4"
```

## 5. Đủ điều kiện phát hành

1. **CPU và tài nguyên.** Khóa SHA-256 binary khi đóng gói. Rà soát giấy phép trước khi phân phối. Worker chạy ở tài khoản riêng, không có mạng hoặc thiết bị đồ họa. Gọi binary cố định bằng `Command` với từng tham số, cách ly tài sản và chặn tham chiếu ngoài thư mục job. Khởi đầu một job, giới hạn CPU, RAM, đĩa và thời gian. Đo p50/p95 từng khâu trên VPS trước khi tăng tải.
2. **Đồng bộ phim.** Thử 117 giây ở 24 fps, đủ 2.808 khung, kiểm tra [âm thanh](../crates/cine3d-engine/src/audio.rs) 48 kHz đạt 5.616.000 mẫu mỗi kênh trước nén. Duyệt cú liếc mắt, chạm sàn và nghiêng đầu của Mầm. Kiểm tra thời điểm chạm khớp tiếng gõ trong một khung. Bản đầu chỉ bật tần số âm thanh chia hết cho fps để tránh sai số do phép chia nguyên.
3. **Khôi phục.** Dừng nhận việc mới ở nhánh thử nếu kiểm tra chất lượng hoặc ngân sách thất bại. Phục hồi phiên bản đã phát hành trước đó, giữ bản gốc và nhật ký lỗi. Kiểm tra lại `cargo test --workspace --locked` với cờ tắt trước khi kết thúc đợt thử.
