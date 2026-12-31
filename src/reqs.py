import ast, glob, importlib.metadata as md, os, re, site, sys

root = sys.argv[1]
skip = {'target', 'node_modules', 'venv', '__pycache__', 'dist', 'build'}
alias = {'PIL': 'Pillow', 'cv2': 'opencv-python', 'yaml': 'PyYAML', 'bs4': 'beautifulsoup4',
         'sklearn': 'scikit-learn', 'discord': 'discord.py', 'dotenv': 'python-dotenv',
         'Crypto': 'pycryptodome', 'serial': 'pyserial'}
local, used = set(), set()
for folder, dirs, files in os.walk(root):
    dirs[:] = [d for d in dirs if d not in skip and not d.startswith('.')]
    local.update(dirs)
    for f in files:
        if not f.endswith('.py'):
            continue
        local.add(f[:-3])
        try:
            with open(os.path.join(folder, f), 'rb') as h:
                tree = ast.parse(h.read())
        except (SyntaxError, ValueError, OSError) as e:
            print(f'No se pudo leer {f}: {e}')
            continue
        for n in ast.walk(tree):
            if isinstance(n, ast.Import):
                used.update(a.name.split('.')[0] for a in n.names)
            elif isinstance(n, ast.ImportFrom) and n.level == 0 and n.module:
                used.add(n.module.split('.')[0])

paths = [p for v in ('.venv', 'venv') for p in glob.glob(os.path.join(root, v, 'lib', 'python*', 'site-packages'))]
installed = {}
for d in md.distributions(path=paths or sys.path + [site.getusersitepackages()]):
    tops = (d.read_text('top_level.txt') or '').split()
    if not tops:
        tops = [f.parts[0].split('.')[0] for f in d.files or [] if f.suffix in ('.py', '.so')]
    for t in tops:
        installed[t] = (d.metadata['Name'], d.version)

norm = lambda s: re.sub(r'[-_.]+', '-', s).lower()
target = os.path.join(root, 'requirements.txt')
old = open(target, encoding='utf-8').read().splitlines() if os.path.exists(target) else []
have = {norm(m[0]) for l in old if (m := re.match(r'[A-Za-z0-9_.-]+', l.strip()))}
new, needed = [], set()
for mod in sorted(used - local - set(sys.stdlib_module_names)):
    name, version = installed.get(mod, (alias.get(mod, mod), None))
    needed.add(norm(name))
    if norm(name) not in have:
        have.add(norm(name))
        new.append(f'{name}=={version}' if version else name)
        if not version:
            print(f'Sin versión (no instalado, revisá el nombre): {name}')
if new:
    with open(target, 'w', encoding='utf-8') as h:
        h.write('\n'.join(old + new) + '\n')
unused = sorted(n for n in have - needed if not n.startswith('-'))
print(f'requirements.txt: {len(new)} agregados' + (f' ({", ".join(new)})' if new else ''))
if unused:
    print('Sin import directo (no se borran): ' + ', '.join(unused))
