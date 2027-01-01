# P3R Linux rice

Desktop Linux có giao diện và chuyển động như Camp Menu của *Persona 3 Reload*, từ màn hình khởi động đến trình mở ứng dụng. Viết bằng Rust và Vulkan cho [niri](https://github.com/YaLTeR/niri).

![Menu mở trên desktop rồi mở một ứng dụng, sau đó là trang chuyển cửa sổ, các workspace và màn hình khoá](docs/screenshots/2027-01-tour.webp)

[Trang web](https://p3r.minhthuan.dev/) · [Cài đặt](#cài-đặt) · [Chơi thử menu trên web](https://p3r-menu.minhthuan.dev/) · [Toàn bộ ảnh](docs/SHOWCASE.md) · [Hướng dẫn sử dụng](docs/HUONG-DAN.md) · [Phím tắt](docs/keybindings.md) · [English](README.md)

> [!IMPORTANT]
> Bạn cần có bản Persona 3 Reload của riêng mình. Repo **không chứa file nào của game**; bạn tự dựng asset từ bản game đó. Đây là dự án fan không chính thức, không liên quan đến ATLUS, SEGA hay Microsoft.

## Desktop chạy theo giờ của game

| ![Cửa sổ lớp học ban ngày, ngoài kia là cây anh đào](docs/screenshots/2026-12-day.jpg) | ![Cũng cửa sổ đó buổi tối, nhân vật chính đứng trước mặt trăng](docs/screenshots/2027-01-evening.jpg) | ![Cũng cửa sổ đó chuyển xanh lá trong Dark Hour](docs/screenshots/2027-01-dark-hour.jpg) |
|---|---|---|
| **Ban ngày,** từ 6 giờ đến 17 giờ, ngoài cửa sổ là cây anh đào | **Buổi tối** trăng lên sau lưng nhân vật chính | **Nửa đêm** là Dark Hour, kéo dài đến 1 giờ |

## Menu dùng được thật

Bấm <kbd>Super</kbd>+<kbd>Space</kbd>. Các mục của Camp Menu mở ra từng phần của desktop.

| | |
|---|---|
| ![Trình mở ứng dụng, Makoto lộn ngược bên cạnh danh sách](docs/screenshots/2026-12-skill.jpg) | **Skill mở ứng dụng.**<br>Gõ vài chữ trong tên rồi bấm Enter. |
| **Equip chọn thiết bị.**<br>Loa, micro, Bluetooth và từng màn hình: tần số quét, độ phân giải, scaling, night light, độ sáng. | ![Độ sáng, tần số quét, độ phân giải và scaling của hai màn hình](docs/screenshots/2026-12-displays.jpg) |
| ![Mỗi cửa sổ có một Persona đại diện](docs/screenshots/2026-12-persona.jpg) | **Persona chuyển cửa sổ.**<br>Mỗi chương trình có một Persona riêng. |
| **Social Link là Wi-Fi.**<br>Mạng và VPN là những người bạn quen. Mạng mới thì hỏi mật khẩu. | ![Danh sách mạng dưới dạng Social Link](docs/screenshots/2026-12-social-link.jpg) |
| ![Chọn workspace như chọn tầng của Tartarus](docs/screenshots/2026-12-space.jpg) | **Workspace là các tầng của Tartarus.**<br><kbd>Super</kbd>+<kbd>Tab</kbd> để leo tháp. |

`Item` là clipboard và file gần đây, `Calendar` đếm ngược tới đêm trăng tròn, `System` khoá, ngủ, tắt máy, `Config` chỉnh phần còn lại. Thông báo đến như thư trong game, màn hình khoá là màn hình tiêu đề, còn mỗi phiên ở màn hình đăng nhập là một ô save.

## Nên biết

- **Nằm cạnh desktop hiện tại của bạn.** Đây là một phiên đăng nhập riêng. Plasma và `~/.config/niri` giữ nguyên, và có một script gỡ phiên này đi. Gói đã cài và asset vẫn còn cho đến khi bạn tự xoá.
- **Rảnh thì không vẽ.** Menu đóng thì không vẽ gì. Khi mở, menu đạt 60 khung hình/giây trên màn 60 Hz với Intel Iris Xe.
- **Để card NVIDIA ngủ** trên laptop có thêm card Intel hoặc AMD.
- **Dựng từ dữ liệu của game.** Bố cục, hình khối và chuyển động đọc từ file đã trích. Phần file không có thì đo từ video.

## Cài đặt

1. Tải mã nguồn:

   ```bash
   git clone https://github.com/AtelierMizumi/p3r-linux-rice
   cd p3r-linux-rice
   ```

2. Dựng asset từ bản game của bạn theo [hướng dẫn asset](docs/install-assets.md). Đây là phần mất thời gian.
3. Cài desktop:

   ```bash
   scripts/setup.sh
   ```

Đăng xuất rồi chọn **P3R Desktop (Niri)**.

`setup.sh` cài gói, build menu và đổi giao diện màn hình đăng nhập. Script hỏi trước khi bắt đầu, và chỉ gọi `sudo` cho phần gói và phiên đăng nhập.

| Tuỳ chọn | Tác dụng |
|---|---|
| `--check` | Cho biết còn thiếu gì, không thay đổi gì |
| `--dry-run` | Chỉ in ra các lệnh, không chạy |
| `--typing` | Cài thêm bộ gõ tiếng Việt và tiếng Nhật, khoảng 330 MB |
| `--no-login-theme` | Giữ nguyên màn hình đăng nhập |
| `--boot-menu` | Đổi luôn giao diện menu khởi động Limine |

<details>
<summary><b>Một máy khác của bạn đã chạy rice này</b></summary>

```bash
# trên máy đang chạy
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# trên máy mới, sau khi chép file đó sang
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

File này chứa một phần của game: chỉ giữ cho riêng bạn.

</details>

| Distro | Tình trạng |
|---|---|
| Arch, CachyOS và họ hàng | Đã thử từ container trắng; dùng hằng ngày trên CachyOS |
| Fedora | Đã thử từ container trắng (Fedora 45) |
| openSUSE Tumbleweed | Đã thử từ container trắng, theo cùng cách |
| Debian testing, Ubuntu | Kho không có `niri`: cài nó trước rồi chạy setup |
| Khác | Tự cài các chương trình rồi dùng `--no-packages` |

Container không có màn hình đăng nhập, nên việc đăng nhập thật mới chỉ thử trên CachyOS.

- **Cập nhật:** `scripts/setup.sh --update`, rồi đăng xuất và đăng nhập lại.
- **Gỡ:** `sudo scripts/uninstall-session.sh`.
- **Chi tiết:** [phiên và màn đăng nhập](docs/install-session.md) · [menu khởi động Limine](docs/install-limine.md)

Mã nguồn theo giấy phép [MIT](LICENSE).
