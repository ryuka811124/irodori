FROM golang:1.25-alpine AS build
ENV CGO_ENABLED=0 GOFLAGS=-trimpath
RUN apk add --no-cache git
RUN git clone --depth 1 --branch RELEASE.2025-10-15T17-29-55Z https://github.com/minio/minio /src
WORKDIR /src
RUN go build -tags kqueue -ldflags "-s -w -X github.com/minio/minio/cmd.ReleaseTag=RELEASE.2025-10-15T17-29-55Z -X github.com/minio/minio/cmd.Version=2025-10-15T17:29:55Z" -o /minio .
FROM alpine:3.22
COPY --from=build /minio /usr/bin/minio
