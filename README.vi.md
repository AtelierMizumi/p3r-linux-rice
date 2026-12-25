# P3R Linux rice

Desktop Linux có giao diện và chuyển động như Camp Menu của *Persona 3 Reload*, từ màn hình khởi động đến trình mở ứng dụng. Viết bằng Rust và Vulkan cho [niri](https://github.com/YaLTeR/niri).

![Camp Menu hiện trên hình nền desktop](docs/screenshots/2026-12-menu.jpg)

[English](README.md) · [Phím tắt](docs/keybindings.md) · [Chơi thử bản web của menu](https://p3r-menu.minhthuan.dev/)

> Dự án fan không chính thức. Repo **không chứa asset của game**: bạn tự trích từ bản game mình sở hữu.

- **Đồng bộ từ đầu đến cuối:** menu khởi động Limine, màn hình đăng nhập SDDM, hình nền, thanh trên, thông báo, khoá màn hình và menu.
- **Menu dùng được thật:** `Skill` mở ứng dụng, gõ được tiếng Việt và tiếng Nhật; `Config` chỉnh âm thanh, độ sáng, mạng; `System` khoá, ngủ, tắt máy.
- **Dựng từ dữ liệu của game,** phần còn thiếu thì đo từ video.
- **Rảnh thì không vẽ,** và chỉ dùng GPU Intel.
- **Là một phiên đăng nhập riêng,** không đụng tới Plasma hay `~/.config/niri`.

## Cài đặt

1. Trích asset: [docs/install-assets.md](docs/install-assets.md)
2. Build: `cargo build --release -p p3r-daemon`
3. Cài phiên đăng nhập, xem trước bằng `--dry-run`: [docs/install-session.md](docs/install-session.md)
4. Tuỳ chọn, menu khởi động: [docs/install-limine.md](docs/install-limine.md)

Mã nguồn theo giấy phép [MIT](LICENSE).
