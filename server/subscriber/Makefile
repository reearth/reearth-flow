test:
	go test -race -v ./...

run:
	docker-compose up --build -d

# The same command ci_subscriber.yml runs.
lint:
	golangci-lint run --timeout=10m

# Rewrites files to fix what golangci-lint can.
lint-fix:
	golangci-lint run --fix

.PHONY: test run lint lint-fix
