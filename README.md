# Rusty-NoName
*This documentation is AI generated*

Rusty-NoName is a web app where organizations can manage members and share profile pages. Its wider product direction, Jobbkartan, is an exploratory idea about helping people see work opportunities beyond familiar places and distance assumptions; it is not a claim that those future features are already built.

## Run locally

Create a local environment file and start the development app:

```sh
cp .env.example .env.dev
./scripts/dev.sh up
```

Press `Ctrl+C` to stop the app. **Careful:** `./scripts/dev.sh down` also removes development data stored in Compose volumes.

## Learn more

- [Documentation home](docs/index.md)
- [Jobbkartan vision](docs/product/jobbkartan.md)
- [Development and testing](docs/development.md)
