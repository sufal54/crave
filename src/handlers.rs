use sanitize_filename::sanitize;
use uuid::Uuid;
use tokio::fs::File;
use tokio::io::{ AsyncWriteExt, AsyncReadExt, AsyncSeekExt, SeekFrom };
use futures_util::{ stream, StreamExt as _ };
use actix_web::web::Bytes;
use actix_web::{ get, post, web, HttpRequest, HttpResponse, Responder };
use std::path::{ PathBuf };

use crate::AppStore;

#[post("/upload/{folder}")]
pub async fn upload_file(
    req: HttpRequest,
    folder: web::Path<String>,
    data: web::Data<AppStore>,
    mut payload: web::Payload
) -> HttpResponse {
    let folder = sanitize(folder.into_inner());

    let content_type = match
        req
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
    {
        Some(s) => s,
        None => {
            return HttpResponse::BadRequest().body("Missing or invalid Content-Type");
        }
    };

    let boundary = match content_type.split("boundary=").nth(1) {
        Some(b) => format!("--{}", b.trim()),
        None => {
            return HttpResponse::BadRequest().body("Missing boundary");
        }
    };

    if
        let Err(e) = tokio::fs::create_dir_all(
            format!("{}/{}", data.home_dir.display(), folder)
        ).await
    {
        eprintln!("Dir create error: {}", e);
        return HttpResponse::InternalServerError().body("Failed to create dir");
    }

    let mut file = None;
    let mut in_file_data = false;
    let mut buffer = Vec::new();
    let mut saved_filename = None;

    while let Some(item) = payload.next().await {
        let chunk = match item {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Payload read error: {}", e);
                return HttpResponse::InternalServerError().finish();
            }
        };

        buffer.extend_from_slice(&chunk);

        loop {
            if !in_file_data {
                if let Some(pos) = find_subsequence(&buffer, b"\r\n\r\n") {
                    let headers = buffer[..pos].to_vec();
                    buffer = buffer.split_off(pos + 4);

                    let headers_str = String::from_utf8_lossy(&headers);
                    if headers_str.contains("filename=") {
                        if let Some(name) = headers_str.split("filename=\"").nth(1) {
                            let filename = name.split('"').next().unwrap_or("file.bin");
                            let extension = filename
                                .rsplit_once('.')
                                .map(|(_, ext)| ext)
                                .unwrap_or("bin");

                            let filename = format!("{}.{}", Uuid::new_v4(), extension);
                            saved_filename = Some(filename.clone());
                            let path = format!(
                                "{}/{}/{}",
                                data.home_dir.display(),
                                folder.clone(),
                                filename
                            );

                            match File::create(&path).await {
                                Ok(f) => {
                                    file = Some(f);
                                }
                                Err(e) => {
                                    eprintln!("File create error: {}", e);
                                    return HttpResponse::InternalServerError().body(
                                        "Failed to create file"
                                    );
                                }
                            }

                            in_file_data = true;
                        }
                    }
                } else {
                    break;
                }
            } else {
                if let Some(pos) = find_subsequence(&buffer, boundary.as_bytes()) {
                    if let Some(f) = file.as_mut() {
                        let end = pos.saturating_sub(2); // remove trailing \r\n
                        if let Err(e) = f.write_all(&buffer[..end]).await {
                            eprintln!("File write error: {}", e);
                            return HttpResponse::InternalServerError().finish();
                        }
                        let _ = f.flush().await;
                    }
                    file = None;
                    in_file_data = false;
                    buffer = buffer.split_off(pos + boundary.len());
                } else {
                    if buffer.len() > boundary.len() {
                        let write_len = buffer.len() - boundary.len();
                        if let Some(f) = file.as_mut() {
                            if let Err(e) = f.write_all(&buffer[..write_len]).await {
                                eprintln!("File write error: {}", e);
                                return HttpResponse::InternalServerError().finish();
                            }
                        }
                        buffer.drain(..write_len);
                    }
                    break;
                }
            }
        }
    }

    if let Some(file) = saved_filename {
        HttpResponse::Ok().body(format!("{}", file))
    } else {
        HttpResponse::Ok().body("")
    }
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

#[get("/file/{folder}/{filename}")]
pub async fn get_file(
    data: web::Data<AppStore>,
    path: web::Path<(String, String)>,
    req: HttpRequest
) -> impl Responder {
    let (folder, filename) = path.into_inner();
    let folder = sanitize(&folder);
    let filename = sanitize(&filename);

    let file_path = format!("{}/{}/{}", data.home_dir.display(), folder, filename);
    let path = PathBuf::from(&file_path);

    if !path.exists() {
        return HttpResponse::NotFound().body("File not found");
    }

    let mut file = match File::open(&path).await {
        Ok(f) => f,
        Err(_) => {
            return HttpResponse::InternalServerError().body("Failed to open file");
        }
    };

    let metadata = match file.metadata().await {
        Ok(m) => m,
        Err(_) => {
            return HttpResponse::InternalServerError().body("Failed to read metadata");
        }
    };
    let file_size = metadata.len();

    let content_type = mime_guess::from_path(&filename).first_or_octet_stream().to_string();

    // Parse Range header safely
    let (status, start, end) = if
        let Some(range_header) = req
            .headers()
            .get("Range")
            .and_then(|v| v.to_str().ok())
    {
        if range_header.starts_with("bytes=") {
            let parts: Vec<_> = range_header[6..].split('-').collect();
            let start = parts[0].parse::<u64>().unwrap_or(0);
            let mut end = parts
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(file_size.saturating_sub(1));

            let start = start.min(file_size.saturating_sub(1));
            end = end.min(file_size.saturating_sub(1));

            if start > end {
                return HttpResponse::RangeNotSatisfiable()
                    .insert_header(("Content-Range", format!("bytes */{}", file_size)))
                    .finish();
            }

            (actix_web::http::StatusCode::PARTIAL_CONTENT, start, end)
        } else {
            (actix_web::http::StatusCode::OK, 0, file_size.saturating_sub(1))
        }
    } else {
        (actix_web::http::StatusCode::OK, 0, file_size.saturating_sub(1))
    };

    let remaining_bytes = end - start + 1;

    if let Err(_) = file.seek(SeekFrom::Start(start)).await {
        return HttpResponse::InternalServerError().body("Failed to seek file");
    }

    let file_stream = stream::unfold(
        (file, remaining_bytes),
        |(mut file, mut remaining)| async move {
            if remaining == 0 {
                return None;
            }

            let chunk_size = (8192).min(remaining as usize);
            let mut buffer = vec![0u8; chunk_size];

            match file.read(&mut buffer).await {
                Ok(n) if n > 0 => {
                    remaining -= n as u64;
                    buffer.truncate(n);
                    Some((Ok::<Bytes, std::io::Error>(Bytes::from(buffer)), (file, remaining)))
                }
                Ok(_) => None,
                Err(e) => Some((Err::<Bytes, std::io::Error>(e), (file, remaining))),
            }
        }
    );

    let mut resp_builder = HttpResponse::build(status);
    resp_builder.insert_header(("Content-Type", content_type));
    resp_builder.insert_header(("Accept-Ranges", "bytes"));
    resp_builder.insert_header(("Content-Disposition", "inline"));

    if status == actix_web::http::StatusCode::PARTIAL_CONTENT {
        resp_builder.insert_header((
            "Content-Range",
            format!("bytes {}-{}/{}", start, end, file_size),
        ));
    }

    resp_builder.streaming(file_stream)
}
