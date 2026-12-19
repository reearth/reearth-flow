FROM arigaio/atlas:1.4.5-community-alpine

WORKDIR /db
COPY atlas.hcl .
COPY migrations migrations

CMD ["migrate", "apply", "--env", "deploy"]
