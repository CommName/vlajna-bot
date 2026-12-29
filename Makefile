IMAGE      ?= vlajna-bot
TAG        ?= latest
REMOTE     ?= commname@lenovoserver.lan
REMOTE_DIR ?= ~/vlajna-bot

.PHONY: build push-image copy-files restart clean-images deploy

## Build the Docker image locally
build:
	docker build -t $(IMAGE):$(TAG) .

## Stream the image to the server over SSH (no registry needed)
push-image: build
	docker save $(IMAGE):$(TAG) | gzip | ssh $(REMOTE) 'gunzip | docker load'

## Copy docker-compose.yml and .env to the server
copy-files:
	ssh $(REMOTE) 'mkdir -p $(REMOTE_DIR)'
	scp docker-compose.yml .env $(REMOTE):$(REMOTE_DIR)/

## Recreate containers whose image or config changed (restarts the bot on the new image)
restart:
	ssh $(REMOTE) 'cd $(REMOTE_DIR) && docker compose up -d --remove-orphans'

## Remove old vlajna-bot images on the server (left dangling once :latest moves to the new image)
clean-images:
	ssh $(REMOTE) 'docker image prune -f --filter "label=app=vlajna-bot"'

## Build, ship, restart vlajna-bot on the server, then remove old images
deploy: push-image copy-files restart
	$(MAKE) clean-images
