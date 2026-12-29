# Песочница (app-sandbox)

Приложение, на котором обкатываем все технологии платформы: SSO, Connect RPC, вызовы между Go и Rust, свой WebSocket, `ws-common`, протокол реального времени, Postgres, Redis, тонкие образы.

- Отдельный репозиторий `app-sandbox`, клонируется рядом с `dim-platform` и `dim-infra`.
- Для прода не предназначено. Временное исключение (решение 24): можно выкатить для проверки на околопродовых условиях; `deploy/` описывает и прод-часть.
- Бойлерплейты потом вырезаются отсюда.

## Состав

```
app-sandbox/
  backend-go/
  backend-rust/
  frontend/
  proto/
    sandbox/hello/v1/hello.proto        Hello: «привет, я Go/Rust, сейчас …»
    sandbox/relay/v1/relay.proto        Relay: попросить второй бэкенд и вернуть ответ
    sandbox/notify/v1/notify.proto      Notify: прислать тост через свой WebSocket
    sandbox/room/v1/room.proto          Room: билеты private/presence, PublishDemo, PublishLobby
    sandbox/chat/v1/chat.proto          чат: открытые комнаты + ЛС, ники, история в Postgres, доставка через ws-common
    sandbox/wscommon/v1/wscommon.proto  эхо через ws-common
    sandbox/draw/v1/draw.proto          Draw: команды и события общей доски
  deploy/                             описание для инфраструктуры (dim-infra/docs/deploy-contract.md)
  Taskfile.yml
```

Оба бэкенда реализуют одни и те же контракты. Поэтому одна страница фронтенда работает с Go и с Rust, а различается только префикс адреса.

Пути на `app-sandbox.localhost` (Caddy снимает префикс через `handle_path`):

| Путь | Куда |
|---|---|
| `/api/go/*` | Go (`127.0.0.1:8100` / `sandbox:8100`): Connect RPC и WebSocket-носитель рисовалки (`/draw/ws`) |
| `/api/rust/*` | Rust (`127.0.0.1:8102` / `sandbox-rust:8102`): те же Connect RPC и `/draw/ws` |
| `/config.json` | JSON с `ssoIssuer` и `wsUrl` |
| всё остальное | фронтенд |

Между собой бэкенды ходят по gRPC поверх HTTP/2 h2c во внутренней сети (`PEER_GRPC_URL`), минуя Caddy.

## Страницы

Два шаблона. Публичный — для страниц без входа: содержимое по центру и переключатель темы внизу. Меню на нём появляется только для ознакомительных страниц, которых пока нет, так что страница входа пустая. Внутренний — для страниц за входом: шапка с меню, именем, темой и выходом.

Тема та же, что у SSO: светлая, тёмная и системная. Пока выбор не сделан, берётся системная. Выбор хранится отдельно от SSO, потому что у сайтов разные origin.

### `/` — приветствие

Доступна без входа, на публичном шаблоне. Короткий текст и кнопка «Войти» по центру. Кнопка отправляет на SSO (Authorization Code + PKCE). После входа — на `/go`. Если вход уже есть, вместо «Войти» показывается «Продолжить».

Остальные страницы на внутреннем шаблоне и только для вошедших. Без токена в памяти страница сразу уводит на SSO, а при живой сессии SSO возвращает без пароля. Так же ведёт себя F5.

Шапка у всех закрытых страниц: имя пользователя, переход между страницами (`Go`, `Rust`, `ws-common`, `Чат`, `Рисовалка`), статус сокета `ws-common`, тема и выход.

### `/go` и `/rust` — проверка Go и Rust

Общий компонент `BackendLabPage` с параметром `backend: "go" | "rust"` и изолированным `BackendTransportScope` (`/api/go` и `/api/rust`):

| Что | Как |
|---|---|
| Привет | Connect `Hello.Greet` → «Привет, я Go/Rust, сейчас HH:MM:SS» |
| Спросить соседний бэкенд | Connect `Relay.AskPeer` → внутренний gRPC h2c `Hello.Greet` с пробросом Bearer-токена → «Привет, я Go, который попросил Rust: …» и зеркально |
| Тост через WS | Connect `Notify.SendToast` → `SendToUser` в `ws-common` → событие `notify` в личном `user` |
| Каналы | карточка `Room`: private + ticket + `client-typing`, public lobby, presence |
### `/ws-common` — проверка ws-common

Сокет к `ws.localhost`, протокол `dim.rt.v1` в объёме `ws-common` ([realtime-protocol.md](../../dim-platform/docs/realtime-protocol.md#кто-говорит-этим-протоколом)). Лента в виде чата, куда падает всё, что пришло и ушло.

| Кнопка | Что происходит | Что в ленте |
|---|---|---|
| Ping | клиент шлёт `Ping` в `ws-common`, тот отвечает `Pong` | «ping → pong, 12 мс» |
| Эхо через Go | Connect `WsCommon.Echo` в Go, Go зовёт `SendToUser` | событие `echo` и `delivered: true` |
| Эхо через Rust | то же через Rust | то же |
| Эхо всем онлайн | бэкенд зовёт `Broadcast` по списку тех, кто сейчас на странице | событие во всех вкладках и у всех пользователей, `delivered_users` |
| Отключиться и отправить | клиент закрывает сокет, затем зовёт эхо | `delivered: false` |

Кроме ручных кнопок — переключатель «авто-ping раз в секунду» с графиком задержки. Так видно, что пульс и переподключение работают.

Пинг сокета виден и вне этой страницы: в шапке бейдж «Сокет: на связи · 12 мс». `RealtimeClient` сам пингует раз в 5 секунд, страница читает `latencyMs` через `useConnectionLatency` (`useSyncExternalStore`).

### `/chat` — чат пользователей

Открытые комнаты (зайти может любой залогиненный) и личные диалоги 1:1 (билет только участникам пары). Realtime — `ws-common`; история и отправка — Connect + Postgres. Над чатом есть переключатель `Go | Rust`: оба бэкенда работают с одной и той же базой `sandbox` (синхронные SQL-миграции и общий `pg_advisory_lock(7258311001)`) и одним `ws-common`, поэтому сообщение, отправленное через Rust, мгновенно видно пользователю на Go. Свой сокет приложения и `Call` не используются.

| Функция | Как сделано |
|---|---|
| комнаты | Connect `Chat.ListRooms` / `CreateRoom`; топики `private:sandbox:chat:<id>` и `presence:sandbox:chat:<id>` |
| ЛС | Connect `Chat.OpenDm` / `ListDms`; топики `private:sandbox:dm:<pair>` и `presence:sandbox:dm:<pair>` (`pair` — два `user_id` по возрастанию) |
| вход | Connect `AuthorizeTopic` → HMAC-билет → `Subscribe` на private + presence |
| история | Connect `ListMessages` (последние 50; курсор `before_id` после реконнекта; не uuid даёт `InvalidArgument`, неизвестный id даёт пустую страницу) |
| отправка | Connect `SendMessage` → строка в Postgres → `PublishToTopic` событие `message`; для ЛС ещё `SendToUser` событие `chat_dm` получателю |
| тост ЛС | на личном `user`-канале; не показывается, если уже открыт этот тред (`/chat?c=…`); клик ведёт в тред |
| автор и ник | автор сообщения — `subject` из токена. Ник хранит чат (таблица `chat_nicknames`), имя из SSO только подсказка при первом входе. Без ника `SendMessage` отказывает (`FailedPrecondition`), и экран ввода ника показывает форму. Строка сообщения хранит только `author_id`, имени в ней нет. Ники отдаёт `GetProfiles` пакетом; клиент кэширует их в TanStack Query и дозапрашивает только тех авторов, чей ник ещё не знает (история, присутствие, ЛС, «печатает…»). Новый ник виден сразу, в старых строках имя не переписывается |
| повтор отправки | если строка сохранилась, ответ успешный; при ошибке публикации `delivered=false`, строка в истории одна |
| «печатает…» | client event `client-typing` на private (fan-out трубы); индикатор гаснет через ~3 с |
| кто онлайн | presence-канал: `presence_state` / `presence_diff` |

Проверять в двух браузерах под разными пользователями: общая комната видна обоим; чужой ЛС третьему не открывается (`permission_denied` на билет / Subscribe).

### `/draw` — общая рисовалка

Один холст 1600×1000 на всех вошедших. Рисуют мышью, пером, пальцем; штрих другого игрока виден, пока он ещё рисует. Транспорт — быстрый ([fast-transport.md](../../dim-platform/docs/fast-transport.md)): WebTransport, а если он не открылся за 1,5 с, WebSocket.

| Элемент | Что делает |
|---|---|
| цвет, толщина 1–255, кисть / ластик | параметры штриха; ластик стирает общую картину |
| «Go» / «Rust» | выбор бэкенда доски: `Go` (`8100` / `8101/udp`) или `Rust` (`8102` / `8103/udp`); у каждого бэкенда свой холст в памяти, при переключении старая сессия закрывается и доска переподключается |
| «Запретить WebTransport» | отправляет попытку WebTransport в никуда, чтобы увидеть таймаут и переход на WebSocket |
| бейдж и счётчики | протокол (WebTransport / WebSocket), время подключения, пинг быстрого канала («пинг 12 мс»: его меряет `CommandChannel` сам, сессия отдаёт значение через `watchLatency`), причина запасного пути, число пакетов быстрой и надёжной полос, «рисуют: N» |

Как идёт штрих:

1. Нажатие — `start` по быстрой полосе. Пока перо движется, раз в 35 мс уходят `move` с накопленными точками (в браузере берутся все объединённые события `getCoalescedEvents`).
2. Отпускание — `end` по быстрой полосе, затем штрих упрощается (Дуглас–Пёкер, 2 пикселя) и уходит `CommitStrokeCmd` по надёжной. Если штрих не помещается в одно сообщение, он режется на куски с общей точкой.
3. Сервер сохраняет штрих и объявляет всем `StrokeCommittedEvt`. Черновик заменяется сохранённым штрихом по этому событию, у автора тоже.
4. Новый игрок командой `JoinCmd` получает `SnapshotEvt`: свой `player_id`, число игроков и все штрихи.

Бинарный формат штриха (little endian): флаги (статус `start`/`move`/`end`/`full`, бит ластика), `strokeId` u16, `seq` u16, толщина u8, цвет RGB, число точек u16, начальная точка u16×2, дальше пары `int8` смещений. Шаг больше 127 режется на несколько. `seq` отбрасывает опоздавшие черновики (быстрая полоса путает порядок). Команды и события описаны в `proto/sandbox/draw/v1/draw.proto`.

У каждого участника доски своя очередь событий (256 записей) и своя горутина, которая отправляет из неё. Комната под своим мьютексом только ставит события в очередь и не ждёт сеть, поэтому медленный клиент не задерживает штрихи остальных. Если очередь переполнена, комната отключает этого участника, остальные рисуют дальше.

Отказы сервера (`not_joined`, `invalid_stroke`, `stroke_too_large`) показываются тостом, черновик пропадает. Если ответа нет, штрих остаётся «неподтверждённым»: он может появиться позже, и позднее событие применится. Доска хранится только в памяти процесса `sandbox`, в базу Postgres не пишется. Перезапуск бэкенда стирает рисунок. Памяти держится не больше 7/8 от `MaxOutboundReliable` (около 3,5 МиБ), чтобы снимок влезал в одно надёжное сообщение. Когда места не хватает, забываются самые старые штрихи, а новые сохраняются. Отклоняется только штрих, который не влезает в доску целиком.

## Модули и границы

Песочница — образец того, как устроены все приложения платформы. Модули небольшие; realtime для чата и тостов идёт через `ws-common` и пакет `dim/ws`. Свой хаб WebSocket приложения (`platform/realtime`) — на следующих шагах.

Go-бэкенд — эталон для Rust: те же границы и те же тесты.

### Слои бэкенда

```
cmd/sandbox            корень процесса: signal, логгер, Build → Run → Close (около 50 строк)
internal/
  config               Load: переменные окружения → Config; ошибка называет переменную
  app                  Build собирает модули и ресурсы, Run запускает серверы, Close закрывает открытое
  server               HTTP-корень: /healthz, /readyz, /api → Connect; без импорта модулей
  api                  Connect-обработчики: тонкий слой, переводит запрос в вызов модуля; ошибки в errors.go;
                       граница входа Authenticator и её реализация BearerAuthenticator
  adapters/
    push               порты модулей → dim/ws (протобуф-конверты только здесь)
    chatwire           доменные значения чата → protobuf-сообщения чата
    fast               быстрый транспорт (dim/fast) ↔ draw: разбор команд drawv1, кодирование событий доски
  modules/
    hello              Hello
    notify             Notify, порт Toaster объявлен в модуле
    relay              запрос соседнего бэкенда, порт Greeter
    room               demo-каналы, билеты, порт Publisher
    chat               комнаты + ЛС, история в Postgres, порты LinePublisher и DMNotifier
    wscommon           эхо через ws-common, порт Pusher
    draw               общая доска: доменные события и фасад Join, Commit, Draft, Leave
  platform/
    db                 пул Postgres, миграции под advisory lock
    delegation         непрозрачный Caller: запрос к соседу от имени пользователя
    session            ID сессии SSO (ParseID)
  topics               общий префикс топиков (sandbox)
test/
  support              fake SSO, токены, fake push, HandlerClient: общие для blackbox
  blackbox             сценарии через Connect и фактический HTTP
  contract             один набор сценариев для store (Memory и Postgres)
```

Кто прислал запрос, решает `Authenticator` (`internal/api/auth.go`): он получает заголовки и возвращает `UserID`. Перехватчик и обработчики знают только этот интерфейс, модули — только `UserID`. Реализация одна, `BearerAuthenticator` поверх общей библиотеки [`dim/auth`](../../dim-platform/libs/dim-auth-go), её выбирает корень сборки. API закрыт для других приложений: токен должен иметь аудиторию `api://app-sandbox` и `client_id` `app-sandbox`. Быстрый транспорт получает токен в своём `AuthRequest`, без заголовков, поэтому `FastAuthenticator` проверяет сам токен. В Rust то же самое сделано трейтами в `crates/sandbox-api`.

Запрос к соседнему бэкенду уходит от имени того же пользователя, но сам токен знают только два адаптера: `BearerAuthenticator`, который принял запрос, и `peer`, который отправляет следующий. Между ними идёт непрозрачный `delegation.Caller` (в Rust крейт `platform-delegation`). Первый адаптер его запечатывает, второй открывает общим `Link`, который корень сборки даёт только им. Обработчик и модуль `relay` передают `Caller` дальше, но прочитать его не могут, и в лог содержимое не попадает. Заголовок `Authorization` и методы вроде `BasicAuth` вне этих двух адаптеров запрещает `scripts/check-credentials.sh`, проверка входит в `task lint`.

Клиент трубы — общий модуль `dim/ws` (`dim-platform/libs/dim-ws`), не `internal/platform/push`. Модули не импортируют `dim/ws`, `dim/fast` и protobuf: их порты принимают доменные типы, а `internal/adapters` переводит их в сообщения.

### Правила

1. **У каждого модуля один публичный интерфейс.** Снаружи видны только интерфейс, его типы и конструктор с явными зависимостями. Внутренности модуля — закрыты.
2. **Модули не знают друг о друге.** Если двум модулям нужно общаться, это идёт через интерфейс в `platform` или событие на шине.
3. **Модуль зависит от интерфейсов, а не от адаптеров.** `notify` получает `UserNotifier`, а не gRPC-клиент. Поэтому адаптер можно подменить в тесте.
4. **Связывание только в корне сборки.** Глобальных синглтонов и `init()` с побочными эффектами нет.
5. **Модуль владеет своими данными.** Свои таблицы (префикс `chat_`), свои топики (`private:sandbox:chat:…` / `dm:…`). Чужие не читает.
6. **Транспорт отдельно от логики.** Connect-обработчик только разбирает вход, зовёт модуль и упаковывает ответ.
7. **Контракт модуля описан в proto.** Connect-методы и payload событий топиков. Go и TypeScript получают типы из одного источника.
8. **Тест модуля идёт через его публичный интерфейс.** Через Connect, как настоящий клиент ([build-test-deploy.md](../../dim-platform/docs/build-test-deploy.md#tests)).
9. **Правило знает владелец.** Модуль отвечает на вопрос («можно ли этому пользователю», «какой топик у комнаты»), а не отдаёт поля наружу. Перевод в proto делает `internal/api` и `internal/adapters`, без правил. Конструктор модуля проверяет обязательные зависимости и возвращает ошибку, если их нет.

### Как граница закрепляется в коде

| Язык | Чем |
|---|---|
| Rust | workspace: `platform-*` и каждый модуль — отдельный crate. Чего нет в `pub` и в `[dependencies]`, того модуль не видит, это проверяет компилятор |
| Go | пакет на модуль в `internal/modules/<имя>`. Правила импортов в `backend-go/.golangci.yml` (depguard), проверка в `task backend-lint`: модуль не импортирует другие модули, `internal/api`, `internal/adapters`, `connect`, `dim/ws` и `dim/fast`; ни один модуль не импортирует protobuf и `gen`; `adapters` не знают `api` и `server`; `platform` не знает о модулях и транспорте; `api` не открывает базу; JWT разбирает только `dim/auth`. Правило forbidigo оставляет модулям из `dim/auth` только `UserID` и `ParseUserID`. Запрещённый импорт роняет линтер |
| TypeScript | `src/features/<имя>/index.ts` — единственный вход в фичу по договорённости. Линтера в проекте нет, правило ничем не проверяется |

### Фронтенд

```
frontend/src/
  app/                   провайдеры, маршруты, шапка
  auth/                  OIDC, токены в памяти
  api/                   Connect transport для /api/go и /api/rust
  realtime/              React/OIDC-адаптеры; ядро клиента — пакет `@dim/rt` (`dim-platform/libs/dim-rt`)
  components/            универсальные компоненты без знания о фичах
    chat/                MessageList, Composer, TypingIndicator, PresenceList
    feedback/            Toast, ResultCard, ConnectionBadge, LatencyChart
    ui/                  shadcn на Base UI
  features/
    hello/               Hello на /go и /rust
    relay/               RelayCard (Go ↔ Rust) на /go и /rust
    notify/              тост
    room/                demo-каналы на /go и /rust
    wscommon/            страница /ws-common
    chat/                страница /chat
    draw/                страница /draw
  pages/                 собирают страницы из фич
```

Компоненты `components/chat` не знают про Connect и топики: их собирает фича `chat`. Фича получает данные через Connect и `@dim/rt`.

## Эталон Go: что копировать

Песочница служит образцом для `app-*` и `backend-rust`. Ниже перечислено, что можно скопировать целиком, и где это лежит. Копируется единица с её тестом, без привязки к чату.

| Единица | Где | Что даёт | Условие переноса |
|---|---|---|---|
| Конфиг | `internal/config/config.go` | `Load` и `FromLookup(lookup)`; типизированный `Config`; ошибка называет переменную; тест идёт без окружения | любой сервис с переменными окружения |
| Сборка и запуск | `internal/app/app.go` | `Build` собирает ресурсы и модули (при ошибке закрывает открытое), `Run` держит серверы и гасит их по отмене, `Close` освобождает ресурсы | `main` остаётся около 50 строк |
| Граница входа | `internal/api/auth.go`, `internal/api/bearer.go` | `Authenticator` и перехватчик; `BearerAuthenticator` поверх `dim/auth`; недоступный SSO — `Unavailable`, остальное — `Unauthenticated` без подробностей | любой Connect-сервис |
| Ошибки API | `internal/api/errors.go` | `connectError(ctx, op, err, rules)` и `ErrorRules` на модуль | любой Connect-сервис |
| Пробы | `internal/server/server.go` | `/healthz` (процесс жив), `/readyz` (проверка `Ready` с таймаутом 2 с, 503 при отказе) | любой сервис |
| Миграции | `internal/platform/db/db.go` | `Migrate` держит `pg_advisory_lock` на одном соединении; каждый файл в своей транзакции | любой сервис с Postgres |
| Контракт store | `test/contract/chatstore_suite_test.go` | один набор сценариев на Memory и Postgres; Postgres-сценарии пропускаются без `SANDBOX_TEST_DATABASE_URL` | любой store с двумя реализациями |
| Общие тестовые помощники | `test/support/*.go` | fake SSO, токены, fake push, `HandlerClient` | blackbox-тесты |
| Границы в линтере | `backend-go/.golangci.yml` | правила depguard по слоям | любой Go-проект с модулями |
| Адаптеры | `internal/adapters/push`, `chatwire`, `fast` | перевод доменных типов в протобуф и обратно; `fast` разбирает команды клиента и кодирует события модуля, golden-тест фиксирует байты на проводе | когда модуль отвечает доменными типами |
| Значения на входе | `internal/modules/chat/values.go` (`ParseRoomID`, `ParseMessageID`, `ParseCursor`), `dim/auth` (`ParseUserID`, им же проверяются id, прочитанные из базы: строка с негодным id не попадает в список, в лог идёт одно предупреждение на вызов: сколько строк пропущено и id нескольких из них, к повреждённому ЛС доступа нет), `internal/platform/session` (`ParseID`) | строка становится типом один раз, при входе: включая курсор `before_id` и список `user_ids` в `EchoMany`; битое значение даёт `InvalidArgument`, а не ошибку базы | везде |

### Коды ошибок

Модуль не выбирает код сам: его таблица `ErrorRules` записана в `internal/api`, и `connectError` применяет её. Ошибка, которую таблица не называет, уходит в лог, а браузер получает `Unknown` с текстом из правила. Внутренние детали до браузера не доходят.

| Модуль | Ошибка домена | Код Connect | Неизвестная ошибка |
|---|---|---|---|
| вход (перехватчик) | нет токена или он не принят | `Unauthenticated`, «authentication failed» | `Unavailable`, если SSO недоступен (`auth.IsTemporary`) |
| `chat` | `ErrBadInput` | `InvalidArgument` | `Internal`, «chat request failed» |
| `chat` | `ErrNicknameRequired` | `FailedPrecondition` | |
| `chat` | `ErrNotFound` | `NotFound` | |
| `chat` | `ErrForbidden`, `ErrForbiddenTopic` | `PermissionDenied` | |
| `room` | `ErrBadInput` | `InvalidArgument` | `Unavailable`, «ws-common is unavailable» |
| `room` | `ErrForbiddenTopic` | `PermissionDenied` | |
| `wscommon` | `ErrBadInput` | `InvalidArgument` | `Unavailable`, «ws-common is unavailable» |
| `notify` | (нет именованных) | | `Unavailable`, «notifications are unavailable» |
| `relay` | `ErrPeerUnavailable` | `Unavailable` | `Unavailable`, «peer backend is unavailable» |

Сообщение именованной ошибки виден клиенту: модуль написал его для клиента. Неизвестная ошибка не показывает причину.

### Новый модуль Go за 10 шагов

1. Описать контракт в `app-sandbox/proto`: Connect-методы и payload событий. Топики строить через `internal/topics`, не писать префикс руками.
2. Создать `internal/modules/<имя>/`. Значения разбирать конструкторами `Parse*` на входе; поля структур делать непубличными.
3. Объявить порты в пакете модуля: интерфейс store, интерфейс доставки. Модуль не импортирует `dim/ws`, `connect` и `internal/adapters`.
4. Написать `Store` и его `Memory`-реализацию. Если нужна база, добавить `internal/platform/db/migrations/NNN_<имя>.sql` и реализацию Postgres.
5. Добавить сценарии в `test/contract`, чтобы Memory и Postgres проходили один набор.
6. Конструктор `New(Deps)` с явными зависимостями. Без обязательной зависимости он возвращает ошибку.
7. Если модуль шлёт через ws-common, написать адаптер в `internal/adapters/push` (или новый пакет) и реализовать порт через `dim/ws`.
8. Описать интерфейс сервиса в `internal/api/services.go`. Написать обработчики в `internal/api/<имя>.go` и таблицу `<имя>Rules` для `connectError`.
9. Подключить модуль в `internal/app/app.go` (`wire`) и передать его в `server.Options`. Если нужен новый слой, добавить правило в `.golangci.yml`.
10. Написать blackbox-тест в `test/blackbox` через Connect и `test/support`, затем `task test` в `app-sandbox`.

## Эталон Rust: что копировать

`app-sandbox/backend-rust` и три общих крейта в `dim-platform/libs/` дают полный паритет с Go-эталоном. Границы модулей держит компилятор Cargo workspace: модуль видит только те крейты, которые явно указаны в его `Cargo.toml`.

### Общие библиотеки (`libs/`)

| Крейт | Что даёт | Кто использует |
|---|---|---|
| `dim-platform/libs/dim-auth-rust` (`dim-auth`) | ES256 JWT-верификатор (`TokenVerifier`, `Principal`, `UserId::parse`) и `JwksCache` (single-flight, backoff, срок ключей, `warm`, тестируемые порты `JwksSource` и `Clock`) | `core-services/ws-common`, `app-sandbox/backend-rust`, все Rust-сервисы |
| `dim-platform/libs/dim-ws-rust` (`dim-ws`) | `WsPushClient` (Connect/gRPC к `ws-common`), `TopicTicketIssuer` (HMAC-SHA256 билеты, совместимые с `ws-common`), `pack`/`unpack` для `Envelope` | `app-sandbox/backend-rust`, все Rust-бэкенды |
| `dim-platform/libs/dim-fast-rust` (`dim-fast`) | серверная сторона `dim.fast.v1`: WebTransport (`wtransport`, QUIC/HTTP3) + WebSocket (`axum`), `Conn`/очереди/лимиты/rate limit, `Endpoint` со встроенным `Ping`/`Pong`, `Router`, `DevCertSet` (авторотация + SHA-256) и `FastService.GetEndpoints` | `app-sandbox/backend-rust`, приложения с быстрым транспортом |

### Слои `backend-rust` (Cargo workspace)

| Единица | Где | Что даёт |
|---|---|---|
| Контракты | `crates/sandbox-proto` | сгенерированные `buffa` + `connectrpc` типы и сервисы из `app-sandbox/proto` |
| Платформа | `crates/platform-{session,topics,db}` | `SessionId::parse`, канонические топики `sandbox`, пул `sqlx` + миграции под `pg_advisory_lock(7258311001)` + `ping` с таймаутом 2 с |
| Модули | `crates/module-{hello,relay,notify,room,wscommon,chat,draw}` | чистый домен, value objects, порты (трейты), in-memory store (`MemoryChatStore`); без зависимостей от `connectrpc`, `dim-ws`, `dim-fast`, `sqlx` и `sandbox-proto` |
| Адаптеры | `crates/adapter-{push,peer,chatwire,chat-pg,fast}` | перевод доменных типов в protobuf / `dim-ws` / `dim-fast` / `sqlx` / gRPC h2c к соседнему бэкенду |
| API-слой | `crates/sandbox-api` | тонкие Connect-обработчики, `auth.rs` (трейт `Authenticator` и `AuthGuard`), `bearer.rs` (`BearerAuthenticator`), `relay.rs` (непрозрачный `Caller` через `CallerSource`), `errors.rs` (табличный маппинг доменных ошибок в `ConnectError`), `fast.rs` (`FastTokenAuthenticator`, `FastEndpointsHandler`) |
| Корень сборки | `crates/sandbox-app` | `Config::load` / `Config::from_lookup`, `App::build` / `App::run` (единый HTTP/1.1 + HTTP/2 h2c сервер через `hyper-util` `auto::Builder` + WebTransport UDP), `/healthz`, `/readyz`, `main.rs` (~60 строк) |
| Сборка образа | `app-sandbox/backend-rust/Dockerfile` | `cargo-chef` + прогон `cargo test --workspace` + статический `x86_64-unknown-linux-musl` + `FROM scratch` (`USER 65532:65532`) |

### Новый модуль Rust за 10 шагов

1. Описать контракт в `app-sandbox/proto`, выполнить `task gen` (`sandbox-proto` обновится автоматически).
2. Создать крейт `crates/module-<имя>/` и добавить его в `[workspace].members` и `[workspace.dependencies]` корневого `Cargo.toml`.
3. Разобрать входные строки value-объектами (`parse`) с приватными полями; объявить порты-трейты в самом модуле. Не добавлять `connectrpc`, `dim-ws`, `dim-fast`, `sqlx` или `sandbox-proto` в `Cargo.toml` модуля.
4. Написать `Memory`-реализацию store внутри модуля (если есть хранилище).
5. Если нужна Postgres, добавить SQL-миграцию в `crates/platform-db/migrations/` (синхронно с Go, если база общая) и адаптер `crates/adapter-<имя>-pg` с контрактным тестовым набором, проходящим и на `Memory`, и на `Postgres`.
6. Если модуль шлёт в `ws-common` или по `dim-fast`, реализовать его порты в `crates/adapter-push` или `crates/adapter-fast`.
7. Добавить тонкий обработчик в `crates/sandbox-api/src/<имя>.rs` и маппинг ошибок в `crates/sandbox-api/src/errors.rs`.
8. Подключить модуль и адаптеры в `crates/sandbox-app/src/lib.rs` (`App::build`) и смонтировать сервис в `build_router`.
9. Добавить blackbox-тест в `crates/sandbox-app/tests/` (через реальный HTTP/Connect-роутер и `support`).
10. Прогнать `cargo clippy --workspace --all-targets -- -D warnings` и `task test` в `app-sandbox`.

### Rust и TLS: если понадобится OpenSSL

Сейчас TLS в Rust-части везде на `rustls` с провайдером `ring`, OpenSSL в `Cargo.lock` нет. Так сборка под `x86_64-unknown-linux-musl` (образ `sandbox-rust`, `ws-common`) проходит без системных библиотек. Если в будущем зависимость потянет OpenSSL (например, `reqwest` с TLS по умолчанию или `native-tls`), сделать это по шагам:

1. Найти источник: `cargo tree -i openssl-sys --workspace -e normal,build`. Чаще всего виноват `default-features` у `reqwest`, `sqlx` или `tokio-tungstenite`. Отключить `default-features` и включить `rustls`-фичу вместо `native-tls`.
2. Не подключать `openssl` напрямую. Если без него нельзя, связать статически (фича `vendored`) и собирать в musl-образе, где есть `musl-dev` и `perl`. Сборка заметно дольше.
3. Проверить, что `cargo tree -i openssl-sys` пустой, и пересобрать образы `sandbox-rust` и `ws-common`. Образы без shell и библиотек должны остаться `FROM scratch`.

Аллокатор в musl-сборках системный. Замер на `sandbox-rust` (musl, release, Hello, 32 параллельных клиента, 10 секунд, три пары прогонов, `crates/sandbox-app/tests/alloc_bench.rs`):

| Аллокатор | Запросов/с | p50 | p99 | Пик RSS тестового процесса |
|---|---|---|---|---|
| системный musl | 6567–6624 | 4,7 мс | 9,3–9,5 мс | около 9 МБ |
| `mimalloc` | 6437–6709 | 4,6–4,8 мс | 8,9–9,6 мс | 31–34 МБ |

Скорость разницы не даёт (разброс между прогонами больше разницы между аллокаторами), а память у `mimalloc` выросла примерно в 3,5 раза. Поэтому в `sandbox-rust` и `ws-common` его не включаем. Замер сделан на лёгком сценарии (Hello, мелкие сообщения) и показывает память всего тестового процесса вместе с клиентом, а не только сервера. Если позже появится тяжёлая нагрузка (большие ответы истории, снимки доски), повторить замер тем же тестом: `cargo test --release --features mimalloc --target x86_64-unknown-linux-musl --test alloc_bench -- --ignored --nocapture`. Для musl нужен `CC_x86_64_unknown_linux_musl=musl-gcc`, как в Dockerfile.

## Тесты песочницы

Blackbox и контрактные тесты (оба бэкенда — Go и Rust):

| Модуль | Сценарий |
|---|---|
| hello | Connect-вызов с токеном возвращает строку с именем бэкенда (`Go` / `Rust`); без токена — `unauthenticated` |
| relay | `AskPeer` дергает соседний `Hello.Greet` по gRPC h2c от имени вызвавшего пользователя и возвращает составной ответ; при недоступном peer — `unavailable` |
| notify | Connect `SendToast` → подставной Push получает `SendToUser` с Toast |
| room | билет на demo-топик; publish уходит в Push |
| chat | CreateRoom → Send → Publish; OpenDm → чужой user без билета; ListMessages возвращает историю; без ника отправка отказана; ник меняет только владелец; публикация с ошибкой не дублирует строку; GetProfiles: порядок и пустой ник для тех, у кого его нет, лимит 100 id, без токена отказ |
| draw | штрихи и порядок у каждого участника; медленный клиент не задерживает `Commit`; переполненный участник отключается, остальные работают; события в байтах на проводе (golden-тест адаптера `fast`), снимок полной доски влезает в бюджет; blackbox по WebSocket и WebTransport (включая pinning `dev_cert_sha256` из `GetEndpoints`) |
| wscommon | подставной Push получает Echo (`Go` / `Rust`) / Broadcast |
| health | `/healthz` отвечает без зависимостей; `/readyz` следует за проверкой (503 при отказе) |
| contract (store) | один набор сценариев на `MemoryStore` и `PostgresStore` (в том числе курсор истории: неизвестный курсор или курсор чужой комнаты даёт пустую страницу); параллельный `Migrate` не ломает схему |
| platform / libs | `dim-auth` на Go и Rust: общий набор примеров токенов, срок ключей, сбой и восстановление SSO, ограничение частоты, смена ключей, одна загрузка на параллельных вызовах; `dim-ws`: совместимость HMAC-билетов с `ws-common`; `dim-fast`: контрактный suite по WS и WebTransport; конфиг; `session.ParseID` |

Фронтенд: Vitest для `@dim/rt`, `@dim/fast`, маршрутизации `/api/go` vs `/api/rust` и локальных адаптеров.
