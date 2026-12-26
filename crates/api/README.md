# hyve-api

The local HTTP API the browser extension saves through: loopback only, token required. It reads and stores files on its own threads and hands library changes to the owner of `App` as `Job`s.

Requests (all need `Authorization: Bearer <token>`):

| Request | Answer |
| --- | --- |
| `GET /v1/status` | `{"app":"Hyve","version":"…"}` |
| `GET /v1/targets` | folders (`id`, `path`) and tag names |
| `POST /v1/save` | body: one JSON line (`file_name`, `name`, `link`, `folder_id`, `tags`, `post`), then the file bytes. Answer: `{"id":1,"new":true}` |

Not here: the screen (`hyve-desktop`) and the extension (`extension/`).
