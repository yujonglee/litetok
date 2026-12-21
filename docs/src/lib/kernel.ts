import { javascriptKernel } from '@stopdividingbyfour/notebook-core';
import * as stopdividingbyfour from 'stopdividingbyfour/wasm';
import * as bench from '../data/bench';
import * as microbench from '../data/microbench';
import * as models from '../data/models';
import * as reports from '../data/reports';
import * as size from '../data/size';
import { fetch } from './fetch';

const modules = {
  stopdividingbyfour,
  'stopdividingbyfour/wasm': stopdividingbyfour,
  './data/bench': bench,
  './data/microbench': microbench,
  './data/models': models,
  './data/reports': reports,
  './data/size': size,
};

export const kernel = javascriptKernel({ modules, fetch });
