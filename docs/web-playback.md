# Triển khai trình phát Cine3D trên Linux

Mục tiêu là mở trang mà máy người xem chưa phải dựng cảnh, tổng hợp âm thanh hay tải MP4. Khi phim đã dựng xong, nút **Phát phim** dùng trình phát có sẵn trong trình duyệt. **Mở bản 3D** dành cho người muốn tương tác hoặc lưu HTML ngoại tuyến. Nếu MP4 lỗi, trang cho thử lại và giữ quyền chọn 3D cho người xem.

## 1. Phạm vi thay đổi

| Thành phần | Hoạt động sau nâng cấp |
|---|---|
| CLI và MCP Rust | Xuất HTML tự chứa theo mẫu [watch.html](../crates/cine3d-engine/src/watch.html). Không cần Node.js để tạo phim. HTML vẫn chứa toàn bộ dữ liệu cảnh và shader. Chỉ tệp HTML mới hoặc đã chuyển đổi có hành vi mới. |
| Bản dựng máy chủ | FFmpeg xuất H.264, yuv420p, AAC, `+faststart`. Nếu có ffprobe, kiểm tra số khung. Khóa thư mục đích khi dựng, kiểm tra lại nội dung đầu vào rồi đổi tên tệp MP4 tạm trên cùng hệ thống tệp. Lượt bị khóa báo lỗi, không tự xếp hàng. |
| Xem 3D | Khi được chọn, khởi tạo một khung xem trước ở trạng thái tạm dừng. Cấu hình nhẹ bắt đầu với 384 × 216. Giới hạn nhịp vẽ theo phim và giảm tải khi thiết bị chậm. Dừng vòng lặp khi tạm dừng hoặc ẩn trang. Tốc độ thực tế phụ thuộc thiết bị. |
| LMS và proxy | Repo này không chứa mã trang Next.js hoặc tuyến phục vụ byte video. Cần xác minh quyền truy cập, cơ chế cache và phản hồi Range trên đường dẫn thật. |

## 2. Biên dịch và thử trên bản sao

Dùng Rust 1.89 trở lên. Cài FFmpeg có libx264, AAC và ffprobe trong PATH của tài khoản chạy dịch vụ. Nếu thiếu FFmpeg, quy trình vẫn có thể xuất ảnh và WAV. Khi đó kiểm tra trường `mp4_url` trước khi gửi liên kết xem phim.

Từ thư mục gốc repo, dùng Bash, Python 3.10 trở lên và Chromium có H.264 cùng SwiftShader. Có thể thêm `--chromium /đường/dẫn/chromium` cho cả hai lệnh kiểm thử nếu đã cài trình duyệt tương thích.

```bash
set -euo pipefail
cargo build --release --workspace --locked
cargo test --workspace --locked -- --include-ignored
staging=$(mktemp -d)
python3 -m venv "$staging/venv"
source "$staging/venv/bin/activate"
python3 -m pip install playwright
python3 -m playwright install chromium
python3 tests/native_playback.py
for film in night-ferry-demo dau-sun-cinema; do
  target/release/cine3d export-web "examples/$film" --out "$staging/$film.html"
  python3 tests/webgl_perf.py "$staging/$film.html"
done
```

[Kiểm thử MP4](../tests/native_playback.py) chạy MCP qua stdio, CLI và FFmpeg thật trên bản sao 24 khung, dùng HTTP giả lập cho iframe. [Kiểm thử WebGL](../tests/webgl_perf.py) điều khiển đồng hồ trình duyệt để kiểm tra giới hạn khung hình và thời gian nghỉ. Cần đo thêm trên điện thoại thật vì các phép thử này không đo pin, nhiệt hay tốc độ mạng di động.

## 3. Nâng cấp từng dự án

1. Lưu bản CLI, MCP, cấu hình dịch vụ, HTML và MP4 hiện tại. Sao chép một phim sang staging, giữ nguyên cấu trúc thư mục và thời gian sửa tệp. Cho các lượt dựng đang chạy kết thúc trước khi đổi phiên bản.
2. Cài đồng thời `target/release/cine3d` và `target/release/cine3d-mcp`. Trỏ `CINE3D_CLI_BIN` đến binary CLI mới. Kiểm tra `CINE3D_PROJECTS_ROOT` là thư mục chứa các dự án. Với LMS cùng miền, đặt `CINE3D_WEB_ORIGIN` là gốc trang web và `CINE3D_PUBLIC_BASE_URL` là gốc trang web nối với `/api/cine3d-files`. Khởi động lại tiến trình MCP theo cách quản lý dịch vụ hiện có.
3. Với dự án hiện tại, dùng `export_web_cinema` để tạo `cinema-player.html` mặc định. Nếu chưa có MP4 hợp lệ, gọi `start_render_job` rồi theo dõi `get_render_job_status`. Chỉ gửi liên kết MP4 khi trạng thái là `completed` và có `mp4_url`. Xác minh `ffprobe_ok` nếu quy trình phát hành bắt buộc kiểm tra khung.
4. Khi dựng xong, CLI làm mới HTML mặc định mang dấu nhận dạng của trình phát mới. Trang đang mở phải tải lại để nhận thay đổi. Tệp `--out` tùy chỉnh cần xuất lại thủ công. Với phim dùng shader SDF v2, làm theo [quy trình chuyển bản cũ](../tools/README.md) để giữ cảnh gốc. Đối chiếu màu, chuyển động và âm thanh trước khi thay tệp.
5. Chỉ đưa một phim lên thử nghiệm sau khi các kiểm tra bên dưới đạt. Làm mới cache HTML và MP4 của phim đó. Theo dõi tỉ lệ lỗi phát, thời gian tới hình đầu và khả năng tua. Mở rộng dần khi ổn định.

**Giới hạn kiểm tra phiên bản.** Khi tạo HTML hoặc tra URL, MP4 phải là tệp thường khác rỗng và thời gian sửa phải bằng hoặc mới hơn `cut.json`, `scene.json` và `score.json` nếu có. Việc sao chép giữ thời gian cũ, chỉnh sửa cùng độ phân giải thời gian của hệ thống tệp hoặc xóa score có thể làm điều kiện này không đủ. Với lịch sử nhiều phiên bản, nên đưa mã phiên bản bất biến vào đường dẫn phát. Bản hiện tại dùng chung `cinema/final.mp4` cho từng dự án. Tệp HTML đã xuất không tự kiểm tra lại khi người dùng mở.

## 4. Nghiệm thu trang thật

- Trang `/cine3d/{slug}` có thể nhúng `/api/cine3d-player/{slug}`. Từ iframe đó, nút phát dùng `/api/cine3d-files/{slug}/cinema/final.mp4` cùng miền. Nếu phục vụ HTML tĩnh, đặt `cinema/final.mp4` cạnh HTML theo đúng cấu trúc dự án. Tệp `file://` chỉ cho mở 3D ngoại tuyến.
- Để giảm cả dung lượng HTML, nhóm LMS nên hiển thị tiêu đề hoặc ảnh bìa trước. Khi người dùng bấm phát mới gắn `src` từ `mp4_url` vào `<video controls playsinline preload="none">`. Chỉ tạo iframe sau khi chọn bản 3D. Kiểm tra quyền ở cả hai tuyến. Chỉ cho tải các tệp được phép, không mở cả thư mục dự án.
- Trên điện thoại và máy tính, mở DevTools trước khi tải. Trang chờ phải có 0 yêu cầu MP4 và 0 WebGL context. Thử phát, tua tới cuối, ẩn tab, quay lại, ngắt mạng và thử lại. Thử cả phim chưa dựng. Sau khi mở 3D và tạm dừng ổn định, không phát sinh khung vẽ mới. Khi xem MP4 ẩn tab, giữ ngoại lệ cho chế độ hình trong hình.
- Kiểm tra bằng một URL MP4 staging được phép truy cập. Dùng GET qua đúng proxy của người xem. Nếu trả `200` kèm toàn tệp, kiểm tra việc chuyển tiếp Range ở proxy và xử lý đọc một phần ở máy chủ gốc. Không suy ra nguyên nhân chỉ từ một mã phản hồi.

```bash
sample=$(mktemp -d)
curl --silent --show-error --max-time 15 --max-filesize 65536 \
  --range 0-63 -D "$sample/headers" -o "$sample/bytes" "$MP4_URL"
grep -iE '^(HTTP/|Content-Range:|Content-Type:|Accept-Ranges:)' "$sample/headers"
wc -c < "$sample/bytes"
```

Kỳ vọng `206 Partial Content`, `Content-Range: bytes 0-63/<tổng số byte>`, MIME `video/mp4` và đúng 64 byte. Thử thêm một khoảng ở giữa phim và một yêu cầu vượt kích thước, kỳ vọng `416` cho khoảng không hợp lệ. Xác minh phiên không được cấp quyền vẫn bị từ chối với cả GET và Range.

## 5. Hoàn tác

Dừng nhận lượt dựng mới, đợi lượt đang chạy khép lại. Phục hồi cặp CLI và MCP, cấu hình cùng bản HTML và MP4 đã duyệt tương ứng. Khởi động lại MCP, làm mới cache và thử lại đường dẫn xem. Giữ nhật ký cùng tệp thử ngoài thư mục phục vụ để điều tra. Việc nâng cấp trình phát độc lập với [kế hoạch thử Sculta và Jolteon](sculta-linux.md).
