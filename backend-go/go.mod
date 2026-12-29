module dim/app-sandbox-backend

go 1.27.3

require (
	connectrpc.com/connect v1.21.1
	dim/auth v0.0.0
	dim/fast v0.0.0
	dim/proto-contracts/gen/go v0.0.0
	dim/ws v0.0.0
	github.com/coder/websocket v1.8.15
	github.com/golang-jwt/jwt/v5 v5.3.1
	github.com/google/uuid v1.6.0
	github.com/jackc/pgx/v5 v5.13.0
	github.com/quic-go/quic-go v0.66.0
	github.com/quic-go/webtransport-go v0.13.0
	google.golang.org/protobuf v1.36.12
)

require (
	github.com/dunglas/httpsfv v1.1.1 // indirect
	github.com/jackc/pgpassfile v1.0.0 // indirect
	github.com/jackc/pgservicefile v0.0.0-20240606120523-5a60cdf6a761 // indirect
	github.com/jackc/puddle/v2 v2.2.3 // indirect
	github.com/quic-go/qpack v0.6.0 // indirect
	golang.org/x/crypto v0.54.0 // indirect
	golang.org/x/net v0.56.0 // indirect
	golang.org/x/sync v0.22.0 // indirect
	golang.org/x/sys v0.47.0 // indirect
	golang.org/x/text v0.41.0 // indirect
)

// Local link to the generated contracts and the platform libraries. A release replaces these with tagged versions.
replace dim/proto-contracts/gen/go => ../../dim-platform/proto-contracts/gen/go

replace dim/auth => ../../dim-platform/libs/dim-auth-go

replace dim/ws => ../../dim-platform/libs/dim-ws

replace dim/fast => ../../dim-platform/libs/dim-fast-go
