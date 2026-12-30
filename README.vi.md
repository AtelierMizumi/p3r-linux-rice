# P3R Linux rice

Desktop Linux có giao diện và chuyển động như Camp Menu của *Persona 3 Reload*, từ màn hình khởi động đến trình mở ứng dụng. Viết bằng Rust và Vulkan cho [niri](https://github.com/YaLTeR/niri).

[![Đăng nhập, màn khóa, menu và Dark Hour](docs/screenshots/showcase.webp)](docs/videos/showcase.mp4)

[Xem video đầy đủ](docs/videos/showcase.mp4) (1080p, không tiếng)

[English](README.md) · [Hướng dẫn sử dụng](docs/HUONG-DAN.md) · [Phím tắt](docs/keybindings.md) · [Chơi thử bản web của menu](https://p3r-menu.minhthuan.dev/)

> Dự án fan không chính thức. Repo **không chứa asset của game**: bạn tự trích từ bản game mình sở hữu.

| ![Camp Menu](docs/screenshots/2026-12-menu.jpg) | ![Trang Displays với hai màn hình](docs/screenshots/2026-12-displays.jpg) |
|---|---|
| **Camp Menu,** `Super+Space` | **Displays:** tần số quét, độ phân giải, scaling, night light, độ sáng chung |
| ![Desktop ban đêm](docs/screenshots/2026-12-desktop.jpg) | ![Trang Persona](docs/screenshots/2026-12-persona.jpg) |
| **Desktop** | **Persona:** mỗi chương trình có một Persona riêng |

Xem thêm ảnh ở [Showcase](docs/SHOWCASE.md).

- **Đồng bộ từ đầu đến cuối:** menu khởi động Limine, màn hình đăng nhập SDDM, hình nền, thanh trên, thông báo, khoá màn hình và menu.
- **Menu dùng được thật:** `Skill` mở ứng dụng, gõ được tiếng Việt và tiếng Nhật; `Equip` chỉnh âm thanh và từng màn hình (tần số quét, độ phân giải, scaling, night light, độ sáng); `Config` chỉnh mạng, nguồn, bộ gõ; `System` khoá, ngủ, tắt máy.
- **Dựng từ dữ liệu của game,** phần còn thiếu thì đo từ video.
- **Mượt theo màn hình, rảnh thì không vẽ:** menu chạy theo tần số quét nếu card theo kịp (60 khung hình/giây trên màn 60 Hz với Intel Iris Xe), và ưu tiên GPU Intel hoặc AMD để card NVIDIA được ngủ.
- **Là một phiên đăng nhập riêng,** không đụng tới Plasma hay `~/.config/niri`.

## Cài đặt

Bạn cần asset dựng từ bản game của chính mình; repo không chứa asset nào.

**Máy mới, khi một máy khác của bạn đã chạy rice này:**

```bash
# trên máy đang chạy
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# trên máy mới, sau khi chép file đó sang
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

File này chứa một phần của game: chỉ giữ cho riêng bạn.

**Lần đầu tiên:** dựng asset từ game theo [docs/install-assets.md](docs/install-assets.md), rồi chạy `scripts/setup.sh`.

`setup.sh` cài gói, build daemon và thêm **P3R Desktop (Niri)** vào màn hình đăng nhập. Script hỏi trước khi bắt đầu, và chỉ gọi `sudo` cho phần gói và phiên đăng nhập. `--dry-run` in ra từng lệnh, `--check` cho biết còn thiếu gì, `--login-theme` chọn màn đăng nhập P3R thay cho theme khác.

| Distro | Tình trạng |
|---|---|
| Arch, CachyOS và họ hàng | Đã thử từ container trắng; dùng hằng ngày trên CachyOS |
| Fedora | Đã thử từ container trắng (Fedora 45), menu và desktop vẽ được ở đó dù không có card đồ họa |
| openSUSE Tumbleweed | Đã thử từ container trắng, theo cùng cách |
| Debian testing, Ubuntu | Kho không có `niri`: cài nó trước rồi chạy setup |
| Khác | Tự cài các chương trình rồi dùng `--no-packages` |

Container không có màn hình đăng nhập, nên việc đăng nhập thật mới chỉ thử trên CachyOS.

- **Cập nhật:** `scripts/setup.sh --update`, rồi đăng xuất và đăng nhập lại.
- **Gỡ:** `sudo scripts/uninstall-session.sh`.
- **Chi tiết:** [phiên và màn đăng nhập](docs/install-session.md) · [menu khởi động Limine](docs/install-limine.md)

Mã nguồn theo giấy phép [MIT](LICENSE).
