⚡ Crave

Crave is a lightweight, high-performance asynchronous file upload and streaming server written in Rust.
It provides fully custom multipart parsing (no external form libraries) and efficient range-based streaming for large files such as videos or binaries.

- 🚀 Features
- ⚙️ Async Multipart Uploads — implemented manually, without third-party crates
- 🧩 UUID-based Filenames — avoids collisions and overwrites
- 🧼 Sanitized Paths — prevents path traversal attacks
- 📡 Range Request Support — enables fast video/audio streaming with HTTP Range headers
- 🪶 Minimal Dependencies — built from scratch using only safe, core crates
- 🧠 Memory-Efficient Streaming — uses stream::unfold for chunked reads
- 📁 Automatic Directory Creation — creates upload folders dynamically

| Component         | Description                                               |
| ----------------- | --------------------------------------------------------- |
| **Language**      | Rust                                                      |
| **Framework**     | Actix-Web                                                 |
| **Async Runtime** | Tokio                                                     |
| **Utilities**     | `uuid`, `sanitize_filename`, `mime_guess`, `futures-util` |

📦 Installation

# Clone the repository

```bash
git clone https://github.com/yourusername/crave.git
cd crave
```

# Build the project

```bash
cargo build --release
```

# Run the server

```bash
cargo run
```

# 🧠 API Endpoints

🔹 POST /upload/{folder} — Upload File

Uploads a file to the given {folder} inside your server’s home_dir.

Example:

```bash
curl -X POST "http://localhost:5782/upload/videos" \
  -F "file=@movie.mp4"
```

Response:

```bash
6f74b67a-f841-4419-bda2-3f3baf7b1f85.mp4
```

✅ The response contains the new UUID-based filename
✅ Automatically creates uploads/videos/ if missing

🔹 GET /file/{folder}/{filename} — Stream File

Streams a file from the given {folder}.
Supports HTTP Range for fast partial playback (e.g. video seeking).

Example:

```bash
curl -O "http://localhost:5782/file/videos/6f74b67a-f841-4419-bda2-3f3baf7b1f85.mp4"
```

Partial Download Example:

```bash
curl -H "Range: bytes=0-1048575" "http://localhost:8080/file/videos/6f74b67a-f841-4419-bda2-3f3baf7b1f85.mp4"
```

✅ Returns correct Content-Range, Content-Type, and Accept-Ranges headers
✅ Streams in 8KB chunks to minimize memory usage

📂 Example Directory Layout

```markdown
uploads/
├── videos/
│ ├── 6f74b67a-f841-4419-bda2-3f3baf7b1f85.mp4
│ └── 8e9b94b1-3c77-4b5a-9d73-90a2f601ab3e.mov
└── images/
├── 1fae4d8e-c3b4-4b2a-a0f8-f0d6f77cf23e.png
└── 7b3e14a2-50e4-48e2-bb3f-1f0d78b26c43.jpg
```

🔒 Security

- 🧹 All filenames and folders are sanitized using sanitize_filename
- 🆔 Uploaded files get UUID names to avoid overwrites
- 🚫 No path traversal possible (e.g., ../ blocked)
- 🧱 Safe file boundaries handled manually for multipart uploads

🧪 Example Response Headers (Streaming)

```makefile
HTTP/1.1 206 Partial Content
Content-Type: video/mp4
Accept-Ranges: bytes
Content-Range: bytes 0-1048575/5242880
```

📝 License

MIT License © 2025 Crave Contributors
You’re free to use, modify, and distribute this project with attribution.
