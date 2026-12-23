# app-sandbox

Песочница для обкатки технологий платформы. Отдельный репозиторий, на продовый сервер не деплоится. Описание: [docs/sandbox.md](../docs/sandbox.md), план по шагам: [docs/roadmap.md](../docs/roadmap.md#6-app-sandbox).

| Путь | Что | Сейчас |
|---|---|---|
| `proto/` | внутренние контракты приложения (`sandbox.hello.v1`, `sandbox.notify.v1`) | шаги 6.2, 6.6 |
| `backend-go/` | эталон Go API: Connect RPC, проверка ES256-токена, модули `hello`, `notify`, `room`, `chat`, `wscommon`, `draw`; сборка в `internal/app`, конфиг в `internal/config` | шаги 6.2, 6.6 и эталон |
| `frontend/` | React + Vite: SSO, `/go` с кнопкой Hello (connect-query), клиент `dim.rt.v1`, бейдж сокета, тосты | шаги 6.2, 6.6 |
| `backend-rust/` | Rust-бэкенд с теми же контрактами | ещё нет |

Устройство бэкенда, что из него копировать и чеклист нового модуля: [docs/sandbox.md](../docs/sandbox.md#эталон-go-что-копировать).

Команды (нужны [Buf](https://buf.build/docs/installation) и плагины `protoc-gen-go`, `protoc-gen-connect-go`, `protoc-gen-es` в `PATH`):

```sh
task gen     # buf generate → backend-go/gen и frontend/src/gen
task test    # gen, затем go vet/test, Vitest и сборка фронтенда
task build   # gen, затем bin/sandbox и frontend/dist
task lint    # golangci-lint с правилами границ модулей (depguard)
```

`task backend-test` берёт администратора Postgres из локальной инфраструктуры (`infra/docker-compose.yml`, `127.0.0.1:55432`) и создаёт в нём отдельную базу на каждый тест. Без `SANDBOX_TEST_DATABASE_URL` контрактные тесты Postgres пропускаются, остальные идут.

Проверки процесса: `GET /healthz` (процесс жив), `GET /readyz` (есть соединение с Postgres, иначе 503). Caddy пропускает наружу только `/api/*`, поэтому пробы доступны на адресе бэкенда для оркестратора.

`task test` и `task build` всегда сначала перегенерируют код из `.proto`. Docker-сборки образов `sandbox` и `sandbox-web` тоже вызывают `buf generate` (контекст — корень `app-sandbox/`).

Общие контракты платформы (`dim.rt.v1`, `dim.ws.v1`) лежат в `../proto-contracts` и подключены локально: `replace` в `backend-go/go.mod` и `file:` в `frontend/package.json`. В Docker они приходят именованным контекстом: `docker build --build-context contracts=../proto-contracts …`. Бэкенду нужны `WS_COMMON_GRPC_URL` (внутренний gRPC-адрес `ws-common`) и `WS_TOPIC_HMAC_SECRET` (тот же секрет, что в `WS_TOPIC_SECRETS` у `ws-common` напротив `app-sandbox`).

Connect codec на фронте задаётся при старте Vite / сборке (не в runtime):

| Переменная | Значение | Когда |
|---|---|---|
| `VITE_CONNECT_BINARY` | `false` | `.env.development` — JSON, удобно в Network |
| `VITE_CONNECT_BINARY` | `true` | `.env.production` и Docker по умолчанию — binary protobuf |

Переопределение без правки файлов:

```sh
VITE_CONNECT_BINARY=true npm run dev      # посмотреть binary локально
VITE_CONNECT_BINARY=false npm run build   # prod-сборка, но JSON
docker build --build-arg VITE_CONNECT_BINARY=false -f frontend/Dockerfile ...
```

После смены переменной для `npm run dev` нужен перезапуск Vite. Бэкенд трогать не нужно: он принимает оба формата.

Запуск на хосте вместе с SSO: `task dev` в [infra](../infra/README.md). Адрес: `https://app-sandbox.localhost`, после входа — `/go`.
