# Nâng cấp bản HTML Cine3D SDF v2 đã xuất

`migrate_sdf.py` dành cho dự án cũ có bản HTML dùng shader SDF. Dùng khi cần giữ đúng hình ảnh từ bộ dựng cũ. Với dự án mới, chạy lệnh Rust `cine3d export-web`. Không cần Python cho MCP, CLI hay trang phát mới.

### Tạo bản thử trên Linux

Tại thư mục gốc repo, dùng Python 3.10 trở lên. Chuẩn bị một **bản sao** dự án bên ngoài thư mục đang phục vụ. Sao chép cả tệp JSON và thư mục `cinema` nếu có, giữ nguyên thời gian sửa đổi. Chỉ dùng HTML do hệ thống tin cậy xuất trực tiếp. Đầu vào là tệp HTML của iframe, không phải trang ngoài của LMS.

```bash
project=/path/to/staging/project
python3 tools/migrate_sdf.py "$project/cinema-player.html" "$project/preview-v2.html"
```

- Công cụ kiểm tra SHA-256 của bố cục sau khi chuẩn hóa tiêu đề và của phần JavaScript SDF v2. Cả hai phải khớp. Tệp đã sửa, tệp lạ hoặc đường dẫn đích đã tồn tại đều bị từ chối. Việc kiểm tra phiên bản không xác minh nguồn gốc hay an toàn của dữ liệu cảnh.
- Đầu ra giữ nguyên chuỗi JSON, shader và giao diện 3D cũ. Trang dùng chung [mẫu phát](../crates/cine3d-engine/src/watch.html) với Rust. Khi chọn 3D, canvas khởi tạo ở chế độ tạm dừng. Trên điện thoại, cấu hình đầu là 216p. Nhấn phát để xem. Bản HTML vẫn chứa dữ liệu cảnh và shader, nên kích thước truyền ban đầu không giảm.
- `mp4_ready=True` cần tệp thường `cinema/final.mp4` khác rỗng, không qua liên kết tượng trưng trong thư mục dự án, có thời gian sửa đổi không cũ hơn `cut.json`, `scene.json` và `score.json` nếu có. Nếu chỉ có HTML và MP4, sau khi xác nhận thủ công đúng phiên bản và giải mã được toàn bộ phim, thêm `--mp4-ready` vào lệnh trên với tên đích mới. Cờ này chỉ thay cho việc đối chiếu khi không còn tệp JSON nào. Kiểm tra thời gian sửa đổi không thay thế đối chiếu nội dung và quyền xem.
- Nếu MP4 chưa sẵn sàng, trang chỉ mở 3D theo thao tác. Khi có phim, chạy lại với đích mới để bật nút MP4. Đường dẫn phát được tính theo vị trí HTML lúc phục vụ. Trang ở `/api/cine3d-player/{slug}` sử dụng `/api/cine3d-files/{slug}/cinema/final.mp4`. Trang HTTP tĩnh dùng `cinema/final.mp4` cùng thư mục. Mở tệp ngoại tuyến chỉ có 3D.

### Nghiệm thu và hoàn tác

1. Phục vụ thử bằng tuyến staging có cùng kiểm tra quyền như trang cũ. Kiểm tra tab Network và Performance. Trước khi bấm không được có request MP4, khởi tạo WebGL hoặc vòng lặp vẽ. Thử phát, tua, ẩn tab, làm hỏng đường dẫn video có chủ đích trên máy thử và thử lại.
2. Bật 3D, kiểm tra khung đầu, tua, tắt bloom, bật tiếng, ghi, tải HTML và mở lại ngoại tuyến. Khi tạm dừng ổn định, không có lượt vẽ mới. Bật tiếng ở bộ dựng v2 vẫn có thể tốn CPU vì tạo âm thanh cục bộ.
3. Sau khi duyệt, chuyển tuyến sang tệp mới hoặc thay tệp theo quy trình phát hành nguyên tử. Giữ bản trước để phục hồi. Cập nhật cache trang đã xuất nếu cần. Không chạy công cụ trên đường xử lý request và không tự động nâng cấp toàn bộ kho phim.
