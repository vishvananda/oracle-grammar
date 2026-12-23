#!/usr/bin/env python3
"""Find and fold rules that repeat a construction the grammar already has.

A copy spells the same words around the same meaning as another rule and differs only in
which child it takes: `event_clause "," my_program` beside `event_clause "," program_sentence`.
Folding it adds `my_program` to the general rule's category and drops the copy.

A contained category is a plain choice whose every ending another choice of the same type
also offers. Merging it puts the larger category in its place.

A form says another rule's meaning with a few words or children replaced, usually for person
or number. `@also` declares it with that rule, so the body and meaning are written once.

    factor.py copies [GENERAL]         list copies by the construction they repeat
    factor.py categories               list contained categories and what contains them
    factor.py fold COPY=GENERAL ...    fold copies
    factor.py merge SMALL=LARGE ...    merge categories
    factor.py forms                    list rules that could be declared as forms
    factor.py declare RULE=BASE ...    declare rules as forms of others
    factor.py baseline                 record the current copies as the most allowed

Folding and merging are not safe by construction. A larger choice can read a text twice, read
one that should be refused, or change which spelling prints first. After an edit compare every
saved outcome with `native-export reading-changes`, then run the affected families and compare
print quality. See docs/factoring.md.
"""
from collections import Counter, defaultdict
from functools import cached_property
import argparse
import copy
import json
from pathlib import Path
import re
import sys

import mined

ROOT = Path(__file__).resolve().parent.parent
BASELINE_PATH = 'tools/copy_baseline.json'
TOKEN = re.compile(r'"(?:[^"\\]|\\.)*"|\'[^\']*\'|[A-Za-z_]\w*|\S')
NOTE = re.compile(r'@(sem|prefer)\s+(.*?)\s*(?:\*/|(?=@sem\b|@prefer\b)|$)', re.S)
ALSO = re.compile(r'/\*\s*@also\s+(\w+)\s*:\s*(.*?)\s*\*/')
CHANGE = re.compile(r'("[^"]*"|\w+)\s*=\s*("[^"]*"|\w+)')
CAPTURE = re.compile(r'\$([A-Za-z_]\w*)')
NAME = re.compile(r'[A-Za-z_]\w*')
WORD = re.compile(r'"[A-Za-z][^"\\]*"')
# Words that stand in for one another as person, number and article change.
FUNCTION_WORDS = frozenset("""a an the this that these those each all any another other one he she
    it they him her them his its their your you is are was were be been has have had do does
    don't doesn't isn't aren't when whenever who whose which if and or in on of from to into
    he's she's it's they're they've you've""".split())
# This many rules may share a construction before the baseline must record them.
UNRECORDED = 2
# A form changes at most this many different words and children, and saves this many bytes.
MAX_CHANGES, MIN_SAVED = 4, 24


class Rule:
    """One declaration: its body, its notes and where they are written."""

    def __init__(self, name, path, entries, notes, lines):
        self.name, self.path, self.entries = name, path, entries
        # The rule that declares this one with `@also`, if any.
        self.base = None
        body = [mined.DEFINITION.match(entries[0][1]).group(2), *(line for _, line in entries[1:])]
        self.tokens = TOKEN.findall(re.sub(r'/\*.*?\*/', ' ', ' '.join(body)))
        self.note_lines = notes
        found = dict(NOTE.findall('\n'.join(lines[i] for i in notes)))
        self.sem, self.prefer = found.get('sem'), found.get('prefer')
        self.forms = [ALSO.search(lines[i]).groups() for i in notes if ALSO.search(lines[i])]
        self.prose = any(not re.search(r'/\*\s*@', lines[i]) for i in notes)

    def form(self, name, changes):
        """The rule `@also` declares under `name`."""
        made = copy.copy(self)
        made.__dict__ = {k: v for k, v in vars(self).items() if k not in ('children', 'choice',
                                                                         'construction')}
        made.name, made.base, made.forms = name, self.name, []
        made.tokens = [changes.get(t, t) for t in self.tokens]
        made.sem = self.sem and CAPTURE.sub(lambda m: '$' + changes.get(m[1], m[1]), self.sem)
        return made

    @cached_property
    def children(self):
        """The rule names in the body, in order, as `$` captures number them."""
        return [t for t in self.tokens if NAME.fullmatch(t)]

    @cached_property
    def choice(self):
        """The names a rule without a meaning passes through, or None."""
        if self.sem is not None:
            return None
        names, separators = self.tokens[::2], self.tokens[1::2]
        plain = all(NAME.fullmatch(t) for t in names) and all(t == '|' for t in separators)
        return names if plain and len(self.tokens) % 2 else None

    @cached_property
    def construction(self):
        """The words and meaning with every child numbered, or None where one is unclear.

        Two rules with one construction differ only in what their children are.
        """
        if self.sem is None or not self.children or len(set(self.children)) != len(self.children):
            return None
        slots = {name: str(i) for i, name in enumerate(self.children)}
        captures = CAPTURE.findall(self.sem)
        if not captures or any(c not in slots for c in captures):
            return None
        words = [f'<{slots[t]}>' if NAME.fullmatch(t) else t for t in self.tokens]
        meaning = CAPTURE.sub(lambda m: f'<{slots[m[1]]}>', ' '.join(self.sem.split()))
        return ' '.join(words), meaning, self.prefer or ''


def read(root=ROOT):
    rules = {}
    for path in mined.grammar_files(root):
        lines = path.read_text().split('\n')
        entries, notes = {}, {}
        for index, line, owner, comments in mined.code(lines):
            if owner is None:
                continue
            if owner not in entries:
                notes[owner] = list(comments)
            entries.setdefault(owner, []).append((index, line))
        for name, found in entries.items():
            rules[name] = Rule(name, path, found, notes[name], lines)
    for rule in list(rules.values()):
        for name, changes in rule.forms:
            rules[name] = rule.form(name, dict(CHANGE.findall(changes)))
    return rules


def constructions(rules):
    """Rules by construction, for each construction that more than one rule declares.

    A form is not a copy: `@also` writes its body and meaning only once.
    """
    found = defaultdict(list)
    for rule in rules.values():
        if rule.construction and not rule.base:
            found[rule.construction].append(rule.name)
    return {key: names for key, names in found.items() if len(names) > 1}


def spelling(construction):
    """A construction as one readable line, which is also its key in the baseline."""
    words, meaning, prefer = construction
    return f'{words} => {meaning}' + (f' @prefer {prefer}' if prefer else '')


def related(old, new):
    """Whether two words are one word in two forms, or two function words."""
    if old[0] != '"':
        return True
    old, new = old[1:-1].lower(), new[1:-1].lower()
    return old[:3] == new[:3] or {old, new} <= FUNCTION_WORDS


def changes(rule, base):
    """What turns `base` into `rule`, as `@also` writes it, or None if nothing small does."""
    if (len(rule.tokens) != len(base.tokens) or rule.prefer != base.prefer
            or rule.sem is None or base.sem is None):
        return None
    found = {}
    for old, new in zip(base.tokens, rule.tokens):
        if (NAME.fullmatch(old) is None) != (NAME.fullmatch(new) is None):
            return None
        if old != new and not (old[0] in '"_' or old[0].isalpha()) or found.get(old, new) != new:
            return None
        found[old] = new
    found = {old: new for old, new in found.items() if old != new}
    words = [t for t in base.tokens if WORD.fullmatch(t)]
    changed = sum(t in found for t in words)
    # The same sentence keeps most of its words, and turns on words and not only children.
    if (not changed or changed * 2 > len(words) or len(found) > MAX_CHANGES
            or sum(NAME.fullmatch(old) is not None for old in found) > 1
            or any(old[0] == '"' and not (WORD.fullmatch(old) and WORD.fullmatch(new))
                   for old, new in found.items())
            or found.keys() & set(found.values())
            or changed > 1 and not all(related(*pair) for pair in found.items())
            or any(new in base.children for new in found.values())):
        return None
    meaning = CAPTURE.sub(lambda m: '$' + found.get(m[1], m[1]), base.sem)
    return found if ' '.join(meaning.split()) == ' '.join(rule.sem.split()) else None


def declaration(name, found):
    return f'/* @also {name}: ' + ', '.join(f'{a}={b}' for a, b in found.items()) + ' */'


def forms(rules):
    """Rules worth declaring as a form of another, with what each changes."""
    alike = defaultdict(list)
    for rule in rules.values():
        if rule.sem is not None and rule.base is None and '"' in ''.join(rule.tokens):
            shape = ''.join('n' if NAME.fullmatch(t) else 'w' if t[0] in '"\'' else t
                            for t in rule.tokens)
            meaning = CAPTURE.sub('$', ' '.join(rule.sem.split()))
            alike[shape, meaning].append(rule)
    found = {}
    for group in alike.values():
        # A rule that declares forms, or explains itself, stays written out.
        bases = sorted(group, key=lambda r: (not r.forms, not r.prose))
        for index, base in enumerate(bases):
            if base.name in found:
                continue
            for rule in bases[index + 1:]:
                if rule.name in found or rule.forms or rule.prose:
                    continue
                changed = changes(rule, base)
                written = len(' '.join(rule.tokens)) + len(rule.sem)
                if changed and written - len(declaration('', changed)) >= MIN_SAVED:
                    found[rule.name] = base.name, changed
    return found


def endings(rules):
    """What each plain choice finally offers."""
    known = {}

    def visit(name, open_names):
        if name in known:
            return known[name]
        rule = rules.get(name)
        if rule is None or rule.choice is None or name in open_names:
            return frozenset([name])
        found = frozenset().union(*(visit(c, open_names | {name}) for c in rule.choice))
        if not open_names:
            known[name] = found
        return found

    return {name: visit(name, frozenset()) for name, rule in rules.items() if rule.choice}


def types(root):
    """The type each shared meaning builds."""
    text = (root/'grammar/syntax/templates.ebnf').read_text()
    return dict(re.findall(r'@sem-template (\w+)\([^)]*\) = ([A-Za-z<>]+)::', text))


def kind(rule, shared):
    """The type a rule's meaning builds, or None where the meaning does not say."""
    if match := re.match(r'%(\w+)', rule.sem or ''):
        return shared.get(match[1])
    match = re.match(r'[A-Za-z<>]+(?=::)', rule.sem or '')
    return match and match[0]


def contained(rules, shared):
    """Each choice, with the larger choices of the same type that offer all it offers."""
    ends = endings(rules)
    offered = defaultdict(set)
    kinds = {}
    for name, found in ends.items():
        for end in found:
            offered[end].add(name)
        common = Counter(filter(None, (kind(rules[e], shared) for e in found if e in rules)))
        kinds[name] = min(common, key=lambda k: (-common[k], k), default=None)
    larger = {}
    for name, found in ends.items():
        if len(found) < 2 or not kinds[name]:
            continue
        holders = set.intersection(*(offered[end] for end in found)) - {name}
        holders = [h for h in holders if ends[h] != found and kinds[h] == kinds[name]]
        if holders:
            larger[name] = sorted(holders, key=lambda h: (len(ends[h]), h))
    return larger


def first_children(rules):
    """The names each rule may begin with, for refusing an edit that recurses at once."""
    found = {}
    for name, rule in rules.items():
        starts, depth, fresh = set(), 0, [True]
        for token in rule.tokens:
            if token == '(':
                fresh.append(fresh[-1])
            elif token == ')':
                fresh.pop()
                fresh[-1] = False
            elif token == '|':
                fresh[-1] = len(fresh) == 1 or fresh[-2]
            elif token in ('?', '*', '+'):
                # What an optional item hides may begin the rule as well.
                fresh[-1] = fresh[-1] or token != '+'
            else:
                if fresh[-1] and NAME.fullmatch(token):
                    starts.add(token)
                fresh[-1] = False
        found[name] = starts
    return found


def reaches(first, start, goal):
    pending, seen = [start], set()
    while pending:
        name = pending.pop()
        if name == goal:
            return True
        if name not in seen:
            seen.add(name)
            pending.extend(first.get(name, ()))
    return False


def declare(root, edits):
    """Replace each rule's own declaration with an `@also` line on its base."""
    rules = read(root)
    lines, drop, above = {}, defaultdict(set), defaultdict(lambda: defaultdict(list))
    for name, base in edits:
        rule, base = rules[name], rules[base]
        changed = changes(rule, base)
        if changed is None or rule.base or base.base or rule.forms:
            raise ValueError(f'{name} is not a form of {base.name}')
        notes = [i for i in base.note_lines if '@' in file_line(lines, base.path, i)]
        at = min(notes, default=base.entries[0][0])
        above[base.path][at].append(declaration(name, changed))
        file_line(lines, rule.path, 0)
        drop[rule.path].update([*rule.note_lines, *(i for i, _ in rule.entries)])
    for path, text in lines.items():
        out = []
        for index, line in enumerate(text):
            out.extend(above[path].get(index, ()))
            if index in drop[path] or (not line.strip() and out and not out[-1].strip()):
                continue
            out.append(line)
        path.write_text('\n'.join(out))


def file_line(lines, path, index):
    if path not in lines:
        lines[path] = path.read_text().split('\n')
    return lines[path][index]


class Edit:
    """Pending changes to the grammar's files."""

    def __init__(self, root=ROOT):
        self.root, self.rules = root, read(root)
        self.first = first_children(self.rules)
        self.lines = {}

    @cached_property
    def contained(self):
        return contained(self.rules, types(self.root))

    def file(self, rule):
        return self.lines.setdefault(rule.path, rule.path.read_text().split('\n'))

    def rule(self, name):
        if name not in self.rules:
            raise ValueError(f'no rule named {name}')
        return self.rules[name]

    def offer(self, category, child):
        """Add `child` to `category` unless it is already offered there."""
        rule = self.rule(category)
        if rule.choice is None:
            raise ValueError(f'{category} is not a plain choice; name one or add it there')
        if child in rule.choice:
            return
        if reaches(self.first, child, category):
            raise ValueError(f'{child} already begins with {category}')
        index = rule.entries[-1][0]
        lines = self.file(rule)
        lines[index] = f'{lines[index].rstrip()} | {child}'
        rule.choice.append(child)
        self.first[category].add(child)

    def fold(self, copy, general):
        copy, general = self.rule(copy), self.rule(general)
        if not copy.construction or copy.construction != general.construction:
            raise ValueError(f'{copy.name} does not repeat the construction of {general.name}')
        for ours, theirs in zip(copy.children, general.children, strict=True):
            if ours != theirs:
                self.offer(theirs, ours)

    def merge(self, small, large):
        """Put `large` where `small` is used; return the rules that must keep `small`."""
        small, large = self.rule(small), self.rule(large)
        if large.name not in self.contained.get(small.name, ()):
            raise ValueError(f'{large.name} does not contain {small.name}')
        kept = []
        for user in self.rules.values():
            if small.name not in user.children or user is small:
                continue
            clash = large.name in user.children or user.children.count(small.name) > 1
            if clash or user is large or reaches(self.first, large.name, user.name):
                kept.append(user.name)
                continue
            self.rename(user, small.name, large.name)
        return kept

    def rename(self, user, old, new):
        lines = self.file(user)
        word = re.compile(rf'(?<![\w$]){old}(?!\w)')
        for index, _ in user.entries:
            head = mined.DEFINITION.match(lines[index]) if index == user.entries[0][0] else None
            start = head.start(2) if head else 0
            parts = re.split(f'({mined.QUOTED.pattern})', lines[index][start:])
            parts[::2] = [word.sub(new, part) for part in parts[::2]]
            lines[index] = lines[index][:start] + ''.join(parts)
        for index in user.note_lines:
            lines[index] = re.sub(rf'\${old}(?!\w)', f'${new}', lines[index])
        user.children[:] = [new if c == old else c for c in user.children]
        user.tokens[:] = [new if t == old else t for t in user.tokens]
        if old in self.first[user.name]:
            self.first[user.name] = self.first[user.name] - {old} | {new}

    def write(self):
        for path, lines in self.lines.items():
            path.write_text('\n'.join(lines))


def pairs(arguments):
    split = [tuple(a.split('=')) for a in arguments]
    if any(len(p) != 2 or not all(p) for p in split):
        raise ValueError('name each edit as FROM=TO')
    return split


def fold(root, edits):
    edit = Edit(root)
    for copy, general in edits:
        edit.fold(copy, general)
    edit.write()
    removed, kept = mined.remove(root, [copy for copy, _ in edits], True)
    return removed, kept


def merge(root, edits):
    edit = Edit(root)
    kept = {small: edit.merge(small, large) for small, large in edits}
    edit.write()
    gone = [small for small, users in kept.items() if not users]
    removed, still_used = mined.remove(root, gone, True)
    return removed, {**{s: u for s, u in kept.items() if u}, **dict.fromkeys(still_used, 'used')}


def counts(root=ROOT):
    return {spelling(key): len(names) for key, names in constructions(read(root)).items()
            if len(names) > UNRECORDED}


def check(root=ROOT):
    """Refuse a new copy of a construction that already has as many as the baseline allows."""
    path = root/BASELINE_PATH
    if not path.is_file():
        return []
    allowed = json.loads(path.read_text())
    found = {spelling(key): names for key, names in constructions(read(root)).items()}
    errors = []
    for key, names in sorted(found.items()):
        limit = allowed.get(key, UNRECORDED)
        if len(names) > limit:
            errors.append(f'{len(names)} rules repeat one construction, {limit} allowed: '
                          f'{", ".join(names[:4])}{"..." if len(names) > 4 else ""}. Add the new '
                          "child to an existing rule's category instead (docs/factoring.md)")
    fewer = [key for key, limit in allowed.items() if len(found.get(key, ())) < limit]
    if fewer:
        errors.append(f'{BASELINE_PATH}: {len(fewer)} constructions have fewer copies than '
                      'recorded; run python3 tools/factor.py baseline')
    return errors


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('--root', type=Path, default=ROOT)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('copies').add_argument('general', nargs='?')
    commands.add_parser('categories')
    commands.add_parser('forms')
    commands.add_parser('baseline')
    for name in ('fold', 'merge', 'declare'):
        commands.add_parser(name).add_argument('edits', nargs='+')
    options = parser.parse_args(arguments)
    if options.command == 'copies':
        found = constructions(read(options.root))
        for key, names in sorted(found.items(), key=lambda item: -len(item[1])):
            if options.general is None or options.general in names:
                print(f'{len(names)}\t{spelling(key)[:160]}\t{" ".join(names)}')
    elif options.command == 'categories':
        for small, large in sorted(contained(read(options.root), types(options.root)).items()):
            print(f'{small}\t{" ".join(large)}')
    elif options.command == 'forms':
        for name, (base, changed) in sorted(forms(read(options.root)).items()):
            print(f'{name}={base}\t{declaration(name, changed)}')
    elif options.command == 'declare':
        declare(options.root, pairs(options.edits))
    elif options.command == 'baseline':
        path = options.root/BASELINE_PATH
        path.write_text(json.dumps(counts(options.root), indent=1, sort_keys=True) + '\n')
    else:
        edit = fold if options.command == 'fold' else merge
        removed, kept = edit(options.root, pairs(options.edits))
        print(json.dumps({'removed': removed, 'kept': kept}, indent=1))


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
