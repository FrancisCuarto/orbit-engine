# Contributing

Thanks for helping! Fork the repository, branch from `develop` and open the pull request into
`develop`. Before you do, these must pass:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`CLAUDE.md` explains the design rules, for people and for AI agents. For a big change, open an issue
first so we can agree on it. Contributions are accepted under the project's
[Apache-2.0 licence](LICENSE). The rest of this page is the maintainers' workflow, in Spanish.

---

# Cómo trabajamos: ramas y entregas

## Ramas permanentes

| Rama | Para qué es | Quién escribe en ella |
| --- | --- | --- |
| `main` | Lo publicado: versiones estables. | Solo merges desde `stage`. |
| `stage` | Pre-lanzamiento: lo que se está probando para la próxima versión. | Solo merges desde `develop`. |
| `develop` | Integración: el trabajo terminado de cada feature. | Merges de ramas de feature (vía Pull Request). |

Nadie hace commits directos en estas tres ramas.

## Una rama por feature

Cada cosa nueva (una funcionalidad, un arreglo, documentación) va en su propia rama,
creada **desde `develop`**:

```bash
git switch develop
git pull
git switch -c feature/<nombre-corto>   # p. ej. feature/agents-tab, fix/save-dirty-flag
```

Prefijos: `feature/` para funcionalidades, `fix/` para arreglos, `docs/` para documentación.
(Las ramas que crea Orca usan el prefijo `<usuario>/`; también valen.)

Cuando la feature está lista:

1. `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` y
   `cargo test --workspace` en verde.
2. Actualiza la documentación que cambie (`README.md`, `docs/`).
3. Sube la rama y abre un Pull Request **hacia `develop`**.
4. La CI (Linux + Windows) tiene que pasar antes de hacer merge.
5. El merge a `develop` lo aprueba el dueño del repositorio, salvo los PRs del desarrollo
   automático (`auto/`, etiqueta `auto`) y los porteos desde Godot (etiqueta `godot-port`),
   que se integran solos cuando pasan la CI y la revisión automática. `stage` y `main` siempre necesitan el OK del dueño.

## Promover una versión

```
feature/* ──PR──▶ develop ──PR──▶ stage ──PR──▶ main
```

- **develop → stage**: cuando un conjunto de features está listo para probarse junto.
  Se prueba Studio a mano con `docs/studio.md` como guía.
- **stage → main**: cuando la versión en `stage` está aprobada. Se etiqueta la versión
  (`git tag v0.2.0`) y la CI prepara los instaladores en un borrador de Release
  (ver [`packaging/README.md`](packaging/README.md)).
- Un arreglo urgente sobre `main` va en `fix/<nombre>` desde `main`, con PR a `main` y
  luego a `develop` para no perderlo.

## CI

`.github/workflows/build.yml` compila, revisa formato y clippy, corre los tests y genera
los binarios para Linux y Windows en cada push y Pull Request a `main`, `stage` y `develop`.

## Documentación

- Guía de usuario de Studio: [`docs/studio.md`](docs/studio.md) y, en inglés, [`docs/studio.en.md`](docs/studio.en.md)
- Lenguaje de escenas (DSL): [`docs/dsl-spec.md`](docs/dsl-spec.md)
- Benchmark de tokens: [`docs/token-benchmark.md`](docs/token-benchmark.md)
- Diseños y planes de cada proyecto: [`docs/superpowers/`](docs/superpowers/)
- Reglas para agentes de IA que trabajan en el repo: [`CLAUDE.md`](CLAUDE.md)
