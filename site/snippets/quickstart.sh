# 1. Write a config with fresh random API keys
valkyr init --path valkyr.toml

# 2. Run the server (listens on 127.0.0.1:7420 by default)
valkyr run --config valkyr.toml

# 3. From another terminal: it answers without a key
curl -s http://127.0.0.1:7420/v1/health
