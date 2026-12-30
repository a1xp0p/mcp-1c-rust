"""Сверка JSON разделов с локальной сборкой до оптимизации. Запуск после truth для обоих наборов."""
import json
from compare_mcp import MCP, OUT


def cases():
    for folder in (OUT, OUT/'holdout'):
        for task in json.loads((folder/'truth.json').read_text(encoding='utf8')):
            group, target = task.split(' ', 1)
            if group not in ('attributes', 'tables', 'values'):
                continue
            kind, name = target.split('.', 1)
            section = 'tabularParts' if group == 'tables' else group
            for tool, args in (
                ('metadata_summary', dict(kind='object', name=name)),
                ('get_object_structure', dict(object_name=name)),
            ):
                for offset, limit in ((0, 1000), (1, 2), (9999, 1)):
                    yield tool, dict(args, object_type=kind, section=section, offset=offset, limit=limit)


def collect(server):
    m = MCP(server)
    try:
        m.start()
        m.calls = 0
        return [json.loads(m.call(tool, **args)) for tool, args in cases()]
    finally:
        m.close()


if __name__ == '__main__':
    expected = collect('baseline')
    if not expected:
        raise ValueError('Нет заданий')
    for run in range(2):
        actual = collect('rust')
        for case, before, after in zip(cases(), expected, actual, strict=True):
            if before != after:
                raise ValueError(f'Ответы различаются {case}')
        print(f'Процесс {run+1}, совпало {len(actual)}/{len(expected)}')
