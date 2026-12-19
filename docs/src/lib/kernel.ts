import { javascriptKernel } from '@litetok/notebook-core';
import * as format from '@litetok/notebook-core/format';
import * as litetok from 'litetok/wasm';
import * as bench from '../data/bench';
import * as microbench from '../data/microbench';
import * as models from '../data/models';
import * as reports from '../data/reports';
import * as size from '../data/size';
import { fetch } from './fetch';

const modules = {
  litetok,
  'litetok/wasm': litetok,
  './data/bench': bench,
  './data/microbench': microbench,
  './data/models': models,
  './data/reports': reports,
  './data/size': size,
  './lib/format': format,
};

export const kernel = javascriptKernel(modules, fetch);
